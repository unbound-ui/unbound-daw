use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MULTICAST_PORT: u16 = 20808;
const DEFAULT_PROTOCOL_VERSION: u16 = 2;
const DEFAULT_TTL_HOPS: u8 = 2;
const DEFAULT_MAX_PACKET_BYTES: usize = 1400;
const MIN_PACKET_BYTES: usize = 64;
const FRAME_HEADER_BYTES: usize = 36;
const FRAME_FOOTER_BYTES: usize = 4;
const FRAME_MAGIC: [u8; 4] = [0x4C, 0x49, 0x4E, 0x4B];

const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 999.0;
const DEFAULT_TEMPO_BPM: f64 = 120.0;

const MIN_QUANTUM_BEATS: f64 = 1.0;
const MAX_QUANTUM_BEATS: f64 = 64.0;
const DEFAULT_QUANTUM_BEATS: f64 = 4.0;

const MICROS_PER_SECOND: f64 = 1_000_000.0;
const MICROS_PER_MINUTE: f64 = 60_000_000.0;
const DEFAULT_DISCOVERY_INTERVAL_MS: u32 = 1000;
const DEFAULT_HEARTBEAT_INTERVAL_MS: u32 = 250;
const DEFAULT_PEER_TIMEOUT_MS: u32 = 5000;
const DEFAULT_CLOCK_WINDOW_SIZE: usize = 16;
const MAX_CLOCK_WINDOW_SIZE: usize = 128;
const DEFAULT_SYNC_TOLERANCE_US: i64 = 2500;
const DEFAULT_PHASE_TOLERANCE_BEATS: f64 = 0.02;
const DEFAULT_MAX_PEERS: usize = 64;
const DEFAULT_MAX_EVENTS: usize = 512;
const DEFAULT_MAX_PENDING_COMMANDS: usize = 32;
const DEFAULT_DEBOUNCE_US: i64 = 15000;
const DEFAULT_MAX_SCHEDULE_HORIZON_US: i64 = 16_000_000;
const DEFAULT_MAX_TEMPO_DELTA_PERCENT: f64 = 25.0;
const EPSILON_VALUE: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq)]
pub enum LinkSyncError {
    InvalidTempoBpm(f64),
    InvalidQuantum(f64),
    InvalidBeatPosition(f64),
    InvalidProtocolVersion(u16),
    InvalidMulticastPort(u16),
    InvalidTtlHops(u8),
    InvalidPacketSize(usize),
    InvalidIntervalMs(String),
    InvalidClockWindow(usize),
    InvalidTolerance(i64),
    InvalidPeerId,
    InvalidSessionId,
    InvalidPeerLabel,
    InvalidClockSample(String),
    InvalidTransition {
        from: TransportState,
        to: TransportState,
    },
    SessionMismatch {
        want: u64,
        got: u64,
    },
    PeerLimitReached(usize),
    PeerNotFound(u64),
    ObserverCannotTrigger,
    CommandDebounced(i64),
    CommandHorizonExceeded(i64),
    CommandNotFound(u64),
    CommandQueueFull(usize),
    TempoDeltaExceeded {
        percent: f64,
        limit: f64,
    },
    FrameCodecError(String),
    ChecksumMismatch {
        want: u32,
        got: u32,
    },
    ClockNotReady(u64),
    InvalidRatio(f64),
    EmptyPeerSet,
}

impl fmt::Display for LinkSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTempoBpm(v) => {
                write!(
                    f,
                    "无效速度值 {v:.3} BPM，允许范围为 {MIN_TEMPO_BPM:.1} 到 {MAX_TEMPO_BPM:.1}"
                )
            }
            Self::InvalidQuantum(v) => {
                write!(
                    f,
                    "无效量子拍数 {v:.3}，允许范围为 {MIN_QUANTUM_BEATS:.1} 到 {MAX_QUANTUM_BEATS:.1}"
                )
            }
            Self::InvalidBeatPosition(v) => {
                write!(f, "无效拍位值 {v:.6}，必须为有限非负实数")
            }
            Self::InvalidProtocolVersion(v) => {
                write!(f, "不支持的协议版本号：{v}")
            }
            Self::InvalidMulticastPort(p) => {
                write!(f, "无效组播端口：{p}，必须为非零端口")
            }
            Self::InvalidTtlHops(t) => {
                write!(f, "无效组播跳数 TTL：{t}，允许范围为 1 到 32")
            }
            Self::InvalidPacketSize(n) => {
                write!(
                    f,
                    "无效报文长度上限：{n} 字节，必须位于 {MIN_PACKET_BYTES} 到 65507 之间"
                )
            }
            Self::InvalidIntervalMs(msg) => {
                write!(f, "无效间隔参数：{msg}")
            }
            Self::InvalidClockWindow(w) => {
                write!(
                    f,
                    "无效时钟滤波窗口：{w}，允许范围为 1 到 {MAX_CLOCK_WINDOW_SIZE}"
                )
            }
            Self::InvalidTolerance(t) => {
                write!(f, "无效同步容差：{t} 微秒，必须大于 0")
            }
            Self::InvalidPeerId => write!(f, "节点标识 PeerId 不能为 0"),
            Self::InvalidSessionId => write!(f, "会话标识 SessionId 不能为 0"),
            Self::InvalidPeerLabel => write!(f, "节点名称不能为空且长度不能超过 64 字符"),
            Self::InvalidClockSample(msg) => write!(f, "无效时钟采样：{msg}"),
            Self::InvalidTransition { from, to } => {
                write!(
                    f,
                    "非法的传输状态转换：{} -> {}",
                    from.label_zh(),
                    to.label_zh()
                )
            }
            Self::SessionMismatch { want, got } => {
                write!(f, "会话标识不匹配：期望 {want}，实际收到 {got}")
            }
            Self::PeerLimitReached(limit) => {
                write!(f, "已达到会话最大节点数上限：{limit}")
            }
            Self::PeerNotFound(id) => {
                write!(f, "未找到节点 PeerId={id}")
            }
            Self::ObserverCannotTrigger => {
                write!(f, "观察者角色节点无权发起起停同步指令")
            }
            Self::CommandDebounced(rem) => {
                write!(f, "指令触发过于频繁，需等待防抖剩余 {rem} 微秒")
            }
            Self::CommandHorizonExceeded(delta) => {
                write!(f, "指令计划时间超出最大预排窗口：{delta} 微秒")
            }
            Self::CommandNotFound(id) => {
                write!(f, "未找到起停指令 id={id}")
            }
            Self::CommandQueueFull(limit) => {
                write!(f, "待确认起停指令队列已满，上限为 {limit}")
            }
            Self::TempoDeltaExceeded { percent, limit } => {
                write!(f, "单次速度跳变幅度 {percent:.2}% 超过阈值 {limit:.2}%")
            }
            Self::FrameCodecError(msg) => write!(f, "协议帧编解码失败：{msg}"),
            Self::ChecksumMismatch { want, got } => {
                write!(f, "协议帧校验和不匹配：期望 {want:#010X}，实际 {got:#010X}")
            }
            Self::ClockNotReady(id) => {
                write!(f, "节点 PeerId={id} 的时钟采样尚未收敛，无法对齐时间线")
            }
            Self::InvalidRatio(r) => {
                write!(f, "无效比例参数 {r:.4}，必须位于 0.0 到 1.0 之间")
            }
            Self::EmptyPeerSet => write!(f, "当前会话中没有可用节点"),
        }
    }
}

impl Error for LinkSyncError {}

pub type LinkSyncResult<T> = Result<T, LinkSyncError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PeerId(u64);

impl PeerId {
    pub fn new(raw: u64) -> LinkSyncResult<Self> {
        if raw == 0 {
            return Err(LinkSyncError::InvalidPeerId);
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> u64 {
        self.0
    }
}

impl fmt::Display for PeerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "peer-{:016x}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionId(u64);

impl SessionId {
    pub fn new(raw: u64) -> LinkSyncResult<Self> {
        if raw == 0 {
            return Err(LinkSyncError::InvalidSessionId);
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> u64 {
        self.0
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "session-{:016x}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimelineId(u64);

impl TimelineId {
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Micros(i64);

impl Micros {
    pub fn new(value: i64) -> Self {
        Self(value)
    }

    pub fn raw(self) -> i64 {
        self.0
    }

    pub fn saturating_add(self, delta: i64) -> Self {
        Self(self.0.saturating_add(delta))
    }

    pub fn saturating_sub(self, other: Self) -> i64 {
        self.0.saturating_sub(other.0)
    }

    pub fn shift(self, offset_us: i64) -> Self {
        Self(self.0.saturating_add(offset_us))
    }
}

impl fmt::Display for Micros {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}us", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct TempoBpm(f64);

impl TempoBpm {
    pub fn new(bpm: f64) -> LinkSyncResult<Self> {
        if !bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&bpm) {
            return Err(LinkSyncError::InvalidTempoBpm(bpm));
        }
        Ok(Self(bpm))
    }

    pub fn default_bpm() -> Self {
        Self(DEFAULT_TEMPO_BPM)
    }

    pub fn value(self) -> f64 {
        self.0
    }

    pub fn micros_per_beat(self) -> f64 {
        MICROS_PER_MINUTE / self.0
    }

    pub fn beats_per_micro(self) -> f64 {
        self.0 / MICROS_PER_MINUTE
    }

    pub fn delta_percent(self, target: Self) -> f64 {
        ((target.0 - self.0).abs() / self.0) * 100.0
    }
}

impl fmt::Display for TempoBpm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.2} BPM", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Quantum(f64);

impl Quantum {
    pub fn new(beats: f64) -> LinkSyncResult<Self> {
        if !beats.is_finite() || !(MIN_QUANTUM_BEATS..=MAX_QUANTUM_BEATS).contains(&beats) {
            return Err(LinkSyncError::InvalidQuantum(beats));
        }
        Ok(Self(beats))
    }

    pub fn default_quantum() -> Self {
        Self(DEFAULT_QUANTUM_BEATS)
    }

    pub fn value(self) -> f64 {
        self.0
    }

    pub fn is_integer(self) -> bool {
        (self.0 - self.0.round()).abs() < EPSILON_VALUE
    }

    pub fn is_power_of_two(self) -> bool {
        if !self.is_integer() {
            return false;
        }
        let n = self.0.round() as u64;
        n > 0 && n.is_power_of_two()
    }
}

impl fmt::Display for Quantum {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.2}q", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct BeatPosition(f64);

impl BeatPosition {
    pub fn new(beats: f64) -> LinkSyncResult<Self> {
        if !beats.is_finite() || beats < 0.0 {
            return Err(LinkSyncError::InvalidBeatPosition(beats));
        }
        Ok(Self(beats))
    }

    pub fn zero() -> Self {
        Self(0.0)
    }

    pub fn value(self) -> f64 {
        self.0
    }

    pub fn phase_in_quantum(self, quantum: Quantum) -> f64 {
        let q = quantum.value();
        let rem = self.0.rem_euclid(q);
        if (q - rem).abs() < EPSILON_VALUE {
            0.0
        } else {
            rem
        }
    }

    pub fn floor_quantum(self, quantum: Quantum) -> Self {
        let q = quantum.value();
        Self((self.0 / q).floor() * q)
    }

    pub fn ceil_quantum(self, quantum: Quantum) -> Self {
        let q = quantum.value();
        let phase = self.phase_in_quantum(quantum);
        if phase < EPSILON_VALUE {
            self
        } else {
            Self(self.0 + (q - phase))
        }
    }

    pub fn distance_to_next_quantum(self, quantum: Quantum) -> f64 {
        let phase = self.phase_in_quantum(quantum);
        if phase < EPSILON_VALUE {
            0.0
        } else {
            quantum.value() - phase
        }
    }
}

impl fmt::Display for BeatPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.4}b", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransportState {
    Stopped,
    ArmedStart,
    Playing,
    ArmedStop,
}

impl TransportState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::ArmedStart => "待量子启动",
            Self::Playing => "播放中",
            Self::ArmedStop => "待量子停止",
        }
    }

    pub fn is_active(self) -> bool {
        matches!(self, Self::Playing | Self::ArmedStop)
    }

    pub fn can_transition_to(self, target: Self) -> bool {
        match (self, target) {
            (a, b) if a == b => true,
            (Self::Stopped, Self::ArmedStart | Self::Playing) => true,
            (Self::ArmedStart, Self::Playing | Self::Stopped) => true,
            (Self::Playing, Self::ArmedStop | Self::Stopped) => true,
            (Self::ArmedStop, Self::Stopped | Self::Playing) => true,
            _ => false,
        }
    }

    pub fn transition(self, target: Self) -> LinkSyncResult<Self> {
        if self.can_transition_to(target) {
            Ok(target)
        } else {
            Err(LinkSyncError::InvalidTransition {
                from: self,
                to: target,
            })
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PeerRole {
    Follower,
    TempoLeader,
    SessionAnchor,
    Observer,
}

impl PeerRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Follower => "从属节点",
            Self::TempoLeader => "速度主控",
            Self::SessionAnchor => "会话锚点",
            Self::Observer => "观察节点",
        }
    }

    pub fn can_trigger_transport(self) -> bool {
        !matches!(self, Self::Observer)
    }

    pub fn anchor_priority(self) -> u8 {
        match self {
            Self::SessionAnchor => 3,
            Self::TempoLeader => 2,
            Self::Follower => 1,
            Self::Observer => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PeerHealth {
    Online,
    Degraded,
    Suspect,
    Expired,
}

impl PeerHealth {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Online => "在线",
            Self::Degraded => "降级",
            Self::Suspect => "疑似失联",
            Self::Expired => "已超时",
        }
    }

    pub fn is_participating(self) -> bool {
        matches!(self, Self::Online | Self::Degraded)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeerCapabilities {
    pub supports_start_stop_sync: bool,
    pub supports_quantum_hint: bool,
    pub supports_phase_lock: bool,
    pub max_sample_rate_hz: u32,
}

impl PeerCapabilities {
    pub fn full_featured() -> Self {
        Self {
            supports_start_stop_sync: true,
            supports_quantum_hint: true,
            supports_phase_lock: true,
            max_sample_rate_hz: 192_000,
        }
    }

    pub fn minimal_follower() -> Self {
        Self {
            supports_start_stop_sync: false,
            supports_quantum_hint: false,
            supports_phase_lock: true,
            max_sample_rate_hz: 48_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkProtocolSpec {
    pub version: u16,
    pub multicast_port: u16,
    pub discovery_interval_ms: u32,
    pub heartbeat_interval_ms: u32,
    pub peer_timeout_ms: u32,
    pub ttl_hops: u8,
    pub max_packet_bytes: usize,
    pub sync_tolerance_us: i64,
    pub phase_tolerance_beats: f64,
    pub enable_start_stop_sync: bool,
    pub max_peers: usize,
    pub max_tempo_delta_percent: f64,
}

impl LinkProtocolSpec {
    pub fn studio_lan() -> Self {
        Self {
            version: DEFAULT_PROTOCOL_VERSION,
            multicast_port: DEFAULT_MULTICAST_PORT,
            discovery_interval_ms: DEFAULT_DISCOVERY_INTERVAL_MS,
            heartbeat_interval_ms: DEFAULT_HEARTBEAT_INTERVAL_MS,
            peer_timeout_ms: DEFAULT_PEER_TIMEOUT_MS,
            ttl_hops: DEFAULT_TTL_HOPS,
            max_packet_bytes: DEFAULT_MAX_PACKET_BYTES,
            sync_tolerance_us: DEFAULT_SYNC_TOLERANCE_US,
            phase_tolerance_beats: DEFAULT_PHASE_TOLERANCE_BEATS,
            enable_start_stop_sync: true,
            max_peers: DEFAULT_MAX_PEERS,
            max_tempo_delta_percent: DEFAULT_MAX_TEMPO_DELTA_PERCENT,
        }
    }

    pub fn live_stage() -> Self {
        Self {
            version: DEFAULT_PROTOCOL_VERSION,
            multicast_port: DEFAULT_MULTICAST_PORT,
            discovery_interval_ms: 500,
            heartbeat_interval_ms: 150,
            peer_timeout_ms: 3000,
            ttl_hops: 1,
            max_packet_bytes: 1200,
            sync_tolerance_us: 1500,
            phase_tolerance_beats: 0.015,
            enable_start_stop_sync: true,
            max_peers: 32,
            max_tempo_delta_percent: 15.0,
        }
    }

    pub fn mobile_wifi() -> Self {
        Self {
            version: DEFAULT_PROTOCOL_VERSION,
            multicast_port: DEFAULT_MULTICAST_PORT,
            discovery_interval_ms: 1500,
            heartbeat_interval_ms: 500,
            peer_timeout_ms: 8000,
            ttl_hops: 4,
            max_packet_bytes: 1024,
            sync_tolerance_us: 8000,
            phase_tolerance_beats: 0.05,
            enable_start_stop_sync: true,
            max_peers: 16,
            max_tempo_delta_percent: 40.0,
        }
    }

    pub fn validate(&self) -> LinkSyncResult<()> {
        if self.version == 0 || self.version > DEFAULT_PROTOCOL_VERSION {
            return Err(LinkSyncError::InvalidProtocolVersion(self.version));
        }
        if self.multicast_port == 0 {
            return Err(LinkSyncError::InvalidMulticastPort(self.multicast_port));
        }
        if self.ttl_hops == 0 || self.ttl_hops > 32 {
            return Err(LinkSyncError::InvalidTtlHops(self.ttl_hops));
        }
        if !(MIN_PACKET_BYTES..=65_507).contains(&self.max_packet_bytes) {
            return Err(LinkSyncError::InvalidPacketSize(self.max_packet_bytes));
        }
        if self.heartbeat_interval_ms == 0 {
            return Err(LinkSyncError::InvalidIntervalMs(
                "心跳间隔必须大于 0".to_string(),
            ));
        }
        if self.discovery_interval_ms < self.heartbeat_interval_ms {
            return Err(LinkSyncError::InvalidIntervalMs(
                "发现间隔不能小于心跳间隔".to_string(),
            ));
        }
        if self.peer_timeout_ms <= self.heartbeat_interval_ms.saturating_mul(2) {
            return Err(LinkSyncError::InvalidIntervalMs(
                "节点超时时间必须大于心跳间隔的两倍".to_string(),
            ));
        }
        if self.sync_tolerance_us <= 0 {
            return Err(LinkSyncError::InvalidTolerance(self.sync_tolerance_us));
        }
        if !self.phase_tolerance_beats.is_finite()
            || self.phase_tolerance_beats <= 0.0
            || self.phase_tolerance_beats >= 1.0
        {
            return Err(LinkSyncError::InvalidRatio(self.phase_tolerance_beats));
        }
        if self.max_peers == 0 || self.max_peers > 256 {
            return Err(LinkSyncError::PeerLimitReached(self.max_peers));
        }
        if !self.max_tempo_delta_percent.is_finite() || self.max_tempo_delta_percent <= 0.0 {
            return Err(LinkSyncError::TempoDeltaExceeded {
                percent: self.max_tempo_delta_percent,
                limit: 100.0,
            });
        }
        Ok(())
    }

    pub fn peer_timeout_us(&self) -> i64 {
        i64::from(self.peer_timeout_ms) * 1000
    }

    pub fn suspect_threshold_us(&self) -> i64 {
        (i64::from(self.peer_timeout_ms) * 600).max(i64::from(self.heartbeat_interval_ms) * 2000)
    }

    pub fn max_payload_bytes(&self) -> usize {
        self.max_packet_bytes
            .saturating_sub(FRAME_HEADER_BYTES + FRAME_FOOTER_BYTES)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockSample {
    pub local_send_us: Micros,
    pub remote_recv_us: Micros,
    pub remote_send_us: Micros,
    pub local_recv_us: Micros,
}

impl ClockSample {
    pub fn new(
        local_send_us: Micros,
        remote_recv_us: Micros,
        remote_send_us: Micros,
        local_recv_us: Micros,
    ) -> LinkSyncResult<Self> {
        if local_recv_us < local_send_us {
            return Err(LinkSyncError::InvalidClockSample(
                "本地接收时间早于本地发送时间".to_string(),
            ));
        }
        if remote_send_us < remote_recv_us {
            return Err(LinkSyncError::InvalidClockSample(
                "远端发送时间早于远端接收时间".to_string(),
            ));
        }
        Ok(Self {
            local_send_us,
            remote_recv_us,
            remote_send_us,
            local_recv_us,
        })
    }

    pub fn rtt_us(&self) -> i64 {
        let total = self.local_recv_us.saturating_sub(self.local_send_us);
        let remote_hold = self.remote_send_us.saturating_sub(self.remote_recv_us);
        total.saturating_sub(remote_hold).max(0)
    }

    pub fn offset_us(&self) -> i64 {
        let a = self.remote_recv_us.saturating_sub(self.local_send_us);
        let b = self.remote_send_us.saturating_sub(self.local_recv_us);
        (a / 2) + (b / 2) + ((a % 2 + b % 2) / 2)
    }

    pub fn quality_score(&self) -> f64 {
        let rtt_ms = (self.rtt_us() as f64) / 1000.0;
        1.0 / (1.0 + (rtt_ms / 10.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockFilterMode {
    MedianWindow,
    MinRtt,
    WeightedRtt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockHealth {
    Uninitialized,
    Converging,
    Locked,
    Jittery,
}

impl ClockHealth {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Uninitialized => "未初始化",
            Self::Converging => "收敛中",
            Self::Locked => "已锁定",
            Self::Jittery => "抖动偏大",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockEstimate {
    pub offset_us: i64,
    pub rtt_us: i64,
    pub jitter_us: f64,
    pub drift_ppm: f64,
    pub confidence: f64,
    pub sample_count: usize,
    pub health: ClockHealth,
}

#[derive(Debug, Clone)]
pub struct ClockEstimator {
    mode: ClockFilterMode,
    window_size: usize,
    samples: Vec<ClockSample>,
    last_estimate: Option<ClockEstimate>,
}

impl ClockEstimator {
    pub fn new(mode: ClockFilterMode, window_size: usize) -> LinkSyncResult<Self> {
        if window_size == 0 || window_size > MAX_CLOCK_WINDOW_SIZE {
            return Err(LinkSyncError::InvalidClockWindow(window_size));
        }
        Ok(Self {
            mode,
            window_size,
            samples: Vec::new(),
            last_estimate: None,
        })
    }

    pub fn push_sample(&mut self, sample: ClockSample) -> ClockEstimate {
        if self.samples.len() >= self.window_size {
            self.samples.remove(0);
        }
        self.samples.push(sample);
        let estimate = self.recompute();
        self.last_estimate = Some(estimate.clone());
        estimate
    }

    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }

    pub fn mode(&self) -> ClockFilterMode {
        self.mode
    }

    pub fn current(&self) -> Option<&ClockEstimate> {
        self.last_estimate.as_ref()
    }

    pub fn remote_to_local(&self, remote_time: Micros) -> Option<Micros> {
        self.last_estimate
            .as_ref()
            .map(|est| remote_time.shift(-est.offset_us))
    }

    pub fn local_to_remote(&self, local_time: Micros) -> Option<Micros> {
        self.last_estimate
            .as_ref()
            .map(|est| local_time.shift(est.offset_us))
    }

    fn recompute(&self) -> ClockEstimate {
        let count = self.samples.len();
        if count == 0 {
            return ClockEstimate {
                offset_us: 0,
                rtt_us: 0,
                jitter_us: 0.0,
                drift_ppm: 0.0,
                confidence: 0.0,
                sample_count: 0,
                health: ClockHealth::Uninitialized,
            };
        }

        let mut offsets: Vec<i64> = self.samples.iter().map(ClockSample::offset_us).collect();
        let mut rtts: Vec<i64> = self.samples.iter().map(ClockSample::rtt_us).collect();

        let (offset_us, rtt_us) = match self.mode {
            ClockFilterMode::MedianWindow => {
                offsets.sort_unstable();
                rtts.sort_unstable();
                let mid = count / 2;
                let med_off = if count % 2 == 1 {
                    offsets[mid]
                } else {
                    (offsets[mid - 1] / 2) + (offsets[mid] / 2)
                };
                let med_rtt = rtts[mid];
                (med_off, med_rtt)
            }
            ClockFilterMode::MinRtt => {
                let mut best = &self.samples[0];
                for s in &self.samples[1..] {
                    if s.rtt_us() < best.rtt_us() {
                        best = s;
                    }
                }
                (best.offset_us(), best.rtt_us())
            }
            ClockFilterMode::WeightedRtt => {
                let mut sum_w = 0.0;
                let mut sum_off = 0.0;
                let mut sum_rtt = 0.0;
                for s in &self.samples {
                    let w = s.quality_score();
                    sum_w += w;
                    sum_off += (s.offset_us() as f64) * w;
                    sum_rtt += (s.rtt_us() as f64) * w;
                }
                if sum_w > EPSILON_VALUE {
                    (
                        (sum_off / sum_w).round() as i64,
                        (sum_rtt / sum_w).round() as i64,
                    )
                } else {
                    (0, 0)
                }
            }
        };

        let mean_off = self
            .samples
            .iter()
            .map(|s| s.offset_us() as f64)
            .sum::<f64>()
            / count as f64;
        let var = self
            .samples
            .iter()
            .map(|s| {
                let d = s.offset_us() as f64 - mean_off;
                d * d
            })
            .sum::<f64>()
            / count as f64;
        let jitter_us = var.sqrt();

        let drift_ppm = if count >= 2 {
            let first = &self.samples[0];
            let last = &self.samples[count - 1];
            let dt = last.local_recv_us.saturating_sub(first.local_recv_us) as f64;
            if dt > 1000.0 {
                let doff = (last.offset_us() - first.offset_us()) as f64;
                (doff / dt) * MICROS_PER_SECOND
            } else {
                0.0
            }
        } else {
            0.0
        };

        let maturity = (count as f64 / 4.0).min(1.0);
        let stability = 1.0 / (1.0 + (jitter_us / 5000.0));
        let confidence = (maturity * stability).clamp(0.0, 1.0);

        let health = if count < 3 {
            ClockHealth::Converging
        } else if jitter_us > 15_000.0 || rtt_us > 50_000 {
            ClockHealth::Jittery
        } else {
            ClockHealth::Locked
        };

        ClockEstimate {
            offset_us,
            rtt_us,
            jitter_us,
            drift_ppm,
            confidence,
            sample_count: count,
            health,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkTimeline {
    pub id: TimelineId,
    pub tempo: TempoBpm,
    pub beat_origin: BeatPosition,
    pub time_origin_us: Micros,
    pub revision: u64,
    pub updated_by: PeerId,
}

impl LinkTimeline {
    pub fn new(
        id: TimelineId,
        tempo: TempoBpm,
        beat_origin: BeatPosition,
        time_origin_us: Micros,
        updated_by: PeerId,
    ) -> Self {
        Self {
            id,
            tempo,
            beat_origin,
            time_origin_us,
            revision: 1,
            updated_by,
        }
    }

    pub fn beat_at_time(&self, time_us: Micros) -> f64 {
        let dt_us = time_us.saturating_sub(self.time_origin_us) as f64;
        let delta_beats = dt_us * self.tempo.beats_per_micro();
        (self.beat_origin.value() + delta_beats).max(0.0)
    }

    pub fn time_at_beat(&self, beat: BeatPosition) -> Micros {
        let delta_beats = beat.value() - self.beat_origin.value();
        let dt_us = (delta_beats * self.tempo.micros_per_beat()).round() as i64;
        self.time_origin_us.saturating_add(dt_us)
    }

    pub fn phase_at_time(&self, time_us: Micros, quantum: Quantum) -> f64 {
        let b = self.beat_at_time(time_us);
        let q = quantum.value();
        let rem = b.rem_euclid(q);
        if (q - rem).abs() < EPSILON_VALUE {
            0.0
        } else {
            rem
        }
    }

    pub fn next_quantum_beat(
        &self,
        time_us: Micros,
        quantum: Quantum,
    ) -> LinkSyncResult<BeatPosition> {
        let current = BeatPosition::new(self.beat_at_time(time_us))?;
        Ok(current.ceil_quantum(quantum))
    }

    pub fn time_at_next_quantum(
        &self,
        time_us: Micros,
        quantum: Quantum,
    ) -> LinkSyncResult<Micros> {
        let target = self.next_quantum_beat(time_us, quantum)?;
        Ok(self.time_at_beat(target))
    }

    pub fn with_tempo(
        &self,
        new_tempo: TempoBpm,
        at_time_us: Micros,
        updated_by: PeerId,
        max_delta_percent: f64,
    ) -> LinkSyncResult<Self> {
        let pct = self.tempo.delta_percent(new_tempo);
        if pct > max_delta_percent {
            return Err(LinkSyncError::TempoDeltaExceeded {
                percent: pct,
                limit: max_delta_percent,
            });
        }
        let anchor_beat = BeatPosition::new(self.beat_at_time(at_time_us))?;
        Ok(Self {
            id: self.id,
            tempo: new_tempo,
            beat_origin: anchor_beat,
            time_origin_us: at_time_us,
            revision: self.revision.saturating_add(1),
            updated_by,
        })
    }

    pub fn force_beat_at_time(
        &self,
        target_beat: BeatPosition,
        at_time_us: Micros,
        updated_by: PeerId,
    ) -> Self {
        Self {
            id: self.id,
            tempo: self.tempo,
            beat_origin: target_beat,
            time_origin_us: at_time_us,
            revision: self.revision.saturating_add(1),
            updated_by,
        }
    }

    pub fn request_beat_at_time(
        &self,
        target_beat: BeatPosition,
        at_time_us: Micros,
        quantum: Quantum,
        updated_by: PeerId,
    ) -> LinkSyncResult<Self> {
        let current_phase = self.phase_at_time(at_time_us, quantum);
        let target_phase = target_beat.phase_in_quantum(quantum);
        let q = quantum.value();
        let mut shift = target_phase - current_phase;
        if shift > q / 2.0 {
            shift -= q;
        } else if shift < -q / 2.0 {
            shift += q;
        }
        let aligned = (self.beat_at_time(at_time_us) + shift).max(0.0);
        let beat = BeatPosition::new(aligned)?;
        Ok(self.force_beat_at_time(beat, at_time_us, updated_by))
    }

    pub fn request_beat_at_start_playing_time(
        &self,
        start_beat: BeatPosition,
        at_time_us: Micros,
        quantum: Quantum,
        updated_by: PeerId,
    ) -> LinkSyncResult<Self> {
        let current = BeatPosition::new(self.beat_at_time(at_time_us))?;
        let next_boundary = current.ceil_quantum(quantum);
        let wait_time = self.time_at_beat(next_boundary);
        Ok(self.force_beat_at_time(start_beat, wait_time, updated_by))
    }

    pub fn phase_error_against(&self, other: &Self, at_time_us: Micros, quantum: Quantum) -> f64 {
        let q = quantum.value();
        let p_self = self.phase_at_time(at_time_us, quantum);
        let p_other = other.phase_at_time(at_time_us, quantum);
        let mut diff = p_other - p_self;
        if diff > q / 2.0 {
            diff -= q;
        } else if diff < -q / 2.0 {
            diff += q;
        }
        diff
    }

    pub fn resolve_conflict(local: &Self, remote: &Self) -> Self {
        if remote.revision > local.revision {
            remote.clone()
        } else if remote.revision < local.revision {
            local.clone()
        } else if remote.updated_by > local.updated_by {
            remote.clone()
        } else {
            local.clone()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeerSnapshot {
    pub id: PeerId,
    pub label: String,
    pub session_id: SessionId,
    pub role: PeerRole,
    pub health: PeerHealth,
    pub last_seen_us: Micros,
    pub joined_at_us: Micros,
    pub capabilities: PeerCapabilities,
    pub timeline_revision: u64,
    pub transport_state: TransportState,
    pub clock_offset_us: i64,
    pub rtt_us: i64,
    pub jitter_us: f64,
    pub drift_ppm: f64,
    pub reported_beat: f64,
}

impl PeerSnapshot {
    pub fn validate_label(label: &str) -> LinkSyncResult<()> {
        let trimmed = label.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 64 {
            return Err(LinkSyncError::InvalidPeerLabel);
        }
        Ok(())
    }

    pub fn is_playing(&self) -> bool {
        self.transport_state.is_active()
    }
}

#[derive(Debug, Clone)]
pub struct PeerRegistry {
    session_id: SessionId,
    max_peers: usize,
    suspect_threshold_us: i64,
    timeout_us: i64,
    peers: BTreeMap<PeerId, PeerSnapshot>,
}

impl PeerRegistry {
    pub fn new(session_id: SessionId, protocol: &LinkProtocolSpec) -> Self {
        Self {
            session_id,
            max_peers: protocol.max_peers,
            suspect_threshold_us: protocol.suspect_threshold_us(),
            timeout_us: protocol.peer_timeout_us(),
            peers: BTreeMap::new(),
        }
    }

    pub fn upsert(&mut self, snapshot: PeerSnapshot) -> LinkSyncResult<bool> {
        if snapshot.session_id != self.session_id {
            return Err(LinkSyncError::SessionMismatch {
                want: self.session_id.raw(),
                got: snapshot.session_id.raw(),
            });
        }
        PeerSnapshot::validate_label(&snapshot.label)?;
        let exists = self.peers.contains_key(&snapshot.id);
        if !exists && self.peers.len() >= self.max_peers {
            return Err(LinkSyncError::PeerLimitReached(self.max_peers));
        }
        self.peers.insert(snapshot.id, snapshot);
        Ok(!exists)
    }

    pub fn get(&self, id: PeerId) -> Option<&PeerSnapshot> {
        self.peers.get(&id)
    }

    pub fn get_mut(&mut self, id: PeerId) -> Option<&mut PeerSnapshot> {
        self.peers.get_mut(&id)
    }

    pub fn remove(&mut self, id: PeerId) -> Option<PeerSnapshot> {
        self.peers.remove(&id)
    }

    pub fn len(&self) -> usize {
        self.peers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.peers.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&PeerId, &PeerSnapshot)> {
        self.peers.iter()
    }

    pub fn heartbeat(&mut self, id: PeerId, now_us: Micros) -> LinkSyncResult<()> {
        let peer = self
            .peers
            .get_mut(&id)
            .ok_or(LinkSyncError::PeerNotFound(id.raw()))?;
        peer.last_seen_us = now_us;
        if peer.health != PeerHealth::Online {
            peer.health = if peer.jitter_us > 15_000.0 {
                PeerHealth::Degraded
            } else {
                PeerHealth::Online
            };
        }
        Ok(())
    }

    pub fn sweep_expired(&mut self, now_us: Micros) -> Vec<PeerId> {
        let mut expired = Vec::new();
        for (id, peer) in &mut self.peers {
            let age = now_us.saturating_sub(peer.last_seen_us);
            if age >= self.timeout_us {
                peer.health = PeerHealth::Expired;
                expired.push(*id);
            } else if age >= self.suspect_threshold_us {
                peer.health = PeerHealth::Suspect;
            } else if peer.jitter_us > 15_000.0 || peer.rtt_us > 50_000 {
                peer.health = PeerHealth::Degraded;
            } else {
                peer.health = PeerHealth::Online;
            }
        }
        for id in &expired {
            self.peers.remove(id);
        }
        expired
    }

    pub fn participating_ids(&self) -> BTreeSet<PeerId> {
        self.peers
            .iter()
            .filter(|(_, p)| p.health.is_participating())
            .map(|(id, _)| *id)
            .collect()
    }

    pub fn participating_count(&self) -> usize {
        self.peers
            .values()
            .filter(|p| p.health.is_participating())
            .count()
    }

    pub fn median_rtt_us(&self) -> Option<i64> {
        let mut rtts: Vec<i64> = self
            .peers
            .values()
            .filter(|p| p.health.is_participating() && p.rtt_us > 0)
            .map(|p| p.rtt_us)
            .collect();
        if rtts.is_empty() {
            return None;
        }
        rtts.sort_unstable();
        Some(rtts[rtts.len() / 2])
    }

    pub fn worst_jitter_us(&self) -> f64 {
        self.peers
            .values()
            .filter(|p| p.health.is_participating())
            .map(|p| p.jitter_us)
            .fold(0.0_f64, f64::max)
    }

    pub fn elect_anchor(&self) -> LinkSyncResult<PeerId> {
        let best = self
            .peers
            .values()
            .filter(|p| p.health.is_participating())
            .max_by(|a, b| {
                a.role
                    .anchor_priority()
                    .cmp(&b.role.anchor_priority())
                    .then_with(|| a.timeline_revision.cmp(&b.timeline_revision))
                    .then_with(|| b.id.cmp(&a.id))
            })
            .ok_or(LinkSyncError::EmptyPeerSet)?;
        Ok(best.id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StartStopCommandKind {
    StartImmediate,
    StartAtQuantum,
    StopImmediate,
    StopAtQuantum,
    ResyncPhase,
}

impl StartStopCommandKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StartImmediate => "立即启动",
            Self::StartAtQuantum => "量子对齐启动",
            Self::StopImmediate => "立即停止",
            Self::StopAtQuantum => "量子对齐停止",
            Self::ResyncPhase => "相位重同步",
        }
    }

    pub fn is_start(self) -> bool {
        matches!(self, Self::StartImmediate | Self::StartAtQuantum)
    }

    pub fn is_stop(self) -> bool {
        matches!(self, Self::StopImmediate | Self::StopAtQuantum)
    }

    pub fn is_quantum_aligned(self) -> bool {
        matches!(self, Self::StartAtQuantum | Self::StopAtQuantum)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StartStopCommand {
    pub id: u64,
    pub source_peer: PeerId,
    pub kind: StartStopCommandKind,
    pub target_beat: BeatPosition,
    pub target_time_us: Micros,
    pub issued_at_us: Micros,
    pub revision: u64,
    pub acknowledged_by: BTreeSet<PeerId>,
    pub committed: bool,
}

impl StartStopCommand {
    pub fn ack_ratio(&self, required_peers: usize) -> f64 {
        if required_peers == 0 {
            return 1.0;
        }
        (self.acknowledged_by.len() as f64 / required_peers as f64).min(1.0)
    }

    pub fn is_due(&self, now_us: Micros) -> bool {
        now_us >= self.target_time_us
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StartStopPolicy {
    pub require_quorum: bool,
    pub min_ack_ratio: f64,
    pub debounce_us: i64,
    pub max_schedule_horizon_us: i64,
    pub auto_align_start_to_quantum: bool,
    pub allow_observer_trigger: bool,
    pub max_pending_commands: usize,
}

impl StartStopPolicy {
    pub fn default_policy() -> Self {
        Self {
            require_quorum: true,
            min_ack_ratio: 0.6,
            debounce_us: DEFAULT_DEBOUNCE_US,
            max_schedule_horizon_us: DEFAULT_MAX_SCHEDULE_HORIZON_US,
            auto_align_start_to_quantum: true,
            allow_observer_trigger: false,
            max_pending_commands: DEFAULT_MAX_PENDING_COMMANDS,
        }
    }

    pub fn validate(&self) -> LinkSyncResult<()> {
        if !self.min_ack_ratio.is_finite() || !(0.0..=1.0).contains(&self.min_ack_ratio) {
            return Err(LinkSyncError::InvalidRatio(self.min_ack_ratio));
        }
        if self.debounce_us < 0 {
            return Err(LinkSyncError::InvalidTolerance(self.debounce_us));
        }
        if self.max_schedule_horizon_us <= 0 {
            return Err(LinkSyncError::CommandHorizonExceeded(
                self.max_schedule_horizon_us,
            ));
        }
        if self.max_pending_commands == 0 {
            return Err(LinkSyncError::CommandQueueFull(0));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct StartStopCoordinator {
    policy: StartStopPolicy,
    next_command_id: u64,
    revision: u64,
    last_issued_us: Option<Micros>,
    pending: BTreeMap<u64, StartStopCommand>,
    committed_count: u64,
}

impl StartStopCoordinator {
    pub fn new(policy: StartStopPolicy) -> LinkSyncResult<Self> {
        policy.validate()?;
        Ok(Self {
            policy,
            next_command_id: 1,
            revision: 0,
            last_issued_us: None,
            pending: BTreeMap::new(),
            committed_count: 0,
        })
    }

    pub fn policy(&self) -> &StartStopPolicy {
        &self.policy
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn committed_count(&self) -> u64 {
        self.committed_count
    }

    pub fn pending_commands(&self) -> Vec<&StartStopCommand> {
        self.pending.values().collect()
    }

    pub fn issue(
        &mut self,
        source_peer: PeerId,
        source_role: PeerRole,
        kind: StartStopCommandKind,
        target_beat: BeatPosition,
        target_time_us: Micros,
        now_us: Micros,
    ) -> LinkSyncResult<StartStopCommand> {
        if !self.policy.allow_observer_trigger && !source_role.can_trigger_transport() {
            return Err(LinkSyncError::ObserverCannotTrigger);
        }
        if let Some(prev) = self.last_issued_us {
            let elapsed = now_us.saturating_sub(prev);
            if elapsed >= 0 && elapsed < self.policy.debounce_us {
                return Err(LinkSyncError::CommandDebounced(
                    self.policy.debounce_us - elapsed,
                ));
            }
        }
        let horizon = target_time_us.saturating_sub(now_us);
        if horizon > self.policy.max_schedule_horizon_us {
            return Err(LinkSyncError::CommandHorizonExceeded(horizon));
        }
        if self.pending.len() >= self.policy.max_pending_commands {
            return Err(LinkSyncError::CommandQueueFull(
                self.policy.max_pending_commands,
            ));
        }
        let id = self.next_command_id;
        self.next_command_id = self.next_command_id.saturating_add(1);
        self.revision = self.revision.saturating_add(1);
        let mut acks = BTreeSet::new();
        acks.insert(source_peer);
        let cmd = StartStopCommand {
            id,
            source_peer,
            kind,
            target_beat,
            target_time_us,
            issued_at_us: now_us,
            revision: self.revision,
            acknowledged_by: acks,
            committed: false,
        };
        self.last_issued_us = Some(now_us);
        self.pending.insert(id, cmd.clone());
        Ok(cmd)
    }

    pub fn acknowledge(&mut self, command_id: u64, peer_id: PeerId) -> LinkSyncResult<bool> {
        let cmd = self
            .pending
            .get_mut(&command_id)
            .ok_or(LinkSyncError::CommandNotFound(command_id))?;
        Ok(cmd.acknowledged_by.insert(peer_id))
    }

    pub fn has_quorum(&self, command_id: u64, participating_peers: usize) -> LinkSyncResult<bool> {
        let cmd = self
            .pending
            .get(&command_id)
            .ok_or(LinkSyncError::CommandNotFound(command_id))?;
        if !self.policy.require_quorum {
            return Ok(true);
        }
        Ok(cmd.ack_ratio(participating_peers) + EPSILON_VALUE >= self.policy.min_ack_ratio)
    }

    pub fn drain_ready(
        &mut self,
        now_us: Micros,
        participating_peers: usize,
    ) -> Vec<StartStopCommand> {
        let mut ready_ids = Vec::new();
        for (id, cmd) in &self.pending {
            let quorum_ok = !self.policy.require_quorum
                || cmd.ack_ratio(participating_peers) + EPSILON_VALUE >= self.policy.min_ack_ratio;
            if cmd.is_due(now_us) && quorum_ok {
                ready_ids.push(*id);
            }
        }
        let mut out = Vec::new();
        for id in ready_ids {
            if let Some(mut cmd) = self.pending.remove(&id) {
                cmd.committed = true;
                self.committed_count = self.committed_count.saturating_add(1);
                out.push(cmd);
            }
        }
        out
    }

    pub fn cancel(&mut self, command_id: u64) -> LinkSyncResult<StartStopCommand> {
        self.pending
            .remove(&command_id)
            .ok_or(LinkSyncError::CommandNotFound(command_id))
    }

    pub fn purge_expired(&mut self, now_us: Micros, grace_us: i64) -> usize {
        let stale: Vec<u64> = self
            .pending
            .iter()
            .filter(|(_, cmd)| now_us.saturating_sub(cmd.target_time_us) > grace_us)
            .map(|(id, _)| *id)
            .collect();
        let count = stale.len();
        for id in stale {
            self.pending.remove(&id);
        }
        count
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkMessageKind {
    Alive = 1,
    Response = 2,
    ByeBye = 3,
    TimelineUpdate = 4,
    StartStopState = 5,
    QuantumHint = 6,
}

impl LinkMessageKind {
    pub fn from_byte(b: u8) -> LinkSyncResult<Self> {
        match b {
            1 => Ok(Self::Alive),
            2 => Ok(Self::Response),
            3 => Ok(Self::ByeBye),
            4 => Ok(Self::TimelineUpdate),
            5 => Ok(Self::StartStopState),
            6 => Ok(Self::QuantumHint),
            other => Err(LinkSyncError::FrameCodecError(format!(
                "未知消息类型字节：{other}"
            ))),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Alive => "节点保活",
            Self::Response => "响应报文",
            Self::ByeBye => "节点离开",
            Self::TimelineUpdate => "时间线更新",
            Self::StartStopState => "起停状态同步",
            Self::QuantumHint => "量子拍提示",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkFrame {
    pub version: u16,
    pub kind: LinkMessageKind,
    pub session_id: SessionId,
    pub sender_id: PeerId,
    pub sequence: u32,
    pub timestamp_us: Micros,
    pub payload: Vec<u8>,
}

fn fnv1a_32(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811C_9DC5;
    for b in bytes {
        hash ^= u32::from(*b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

impl LinkFrame {
    pub fn encode(&self, max_packet_bytes: usize) -> LinkSyncResult<Vec<u8>> {
        let total = FRAME_HEADER_BYTES + self.payload.len() + FRAME_FOOTER_BYTES;
        if total > max_packet_bytes {
            return Err(LinkSyncError::InvalidPacketSize(total));
        }
        let mut buf = Vec::with_capacity(total);
        buf.extend_from_slice(&FRAME_MAGIC);
        buf.extend_from_slice(&self.version.to_be_bytes());
        buf.push(self.kind as u8);
        buf.push(0);
        buf.extend_from_slice(&self.session_id.raw().to_be_bytes());
        buf.extend_from_slice(&self.sender_id.raw().to_be_bytes());
        buf.extend_from_slice(&self.sequence.to_be_bytes());
        buf.extend_from_slice(&self.timestamp_us.raw().to_be_bytes());
        buf.extend_from_slice(&self.payload);
        let crc = fnv1a_32(&buf);
        buf.extend_from_slice(&crc.to_be_bytes());
        Ok(buf)
    }

    pub fn decode(bytes: &[u8], target_version: u16) -> LinkSyncResult<Self> {
        if bytes.len() < FRAME_HEADER_BYTES + FRAME_FOOTER_BYTES {
            return Err(LinkSyncError::FrameCodecError(
                "报文长度不足最小帧头要求".to_string(),
            ));
        }
        if bytes[0..4] != FRAME_MAGIC {
            return Err(LinkSyncError::FrameCodecError(
                "报文魔数校验失败".to_string(),
            ));
        }
        let body_len = bytes.len() - FRAME_FOOTER_BYTES;
        let want_crc = u32::from_be_bytes([
            bytes[body_len],
            bytes[body_len + 1],
            bytes[body_len + 2],
            bytes[body_len + 3],
        ]);
        let actual_crc = fnv1a_32(&bytes[..body_len]);
        if want_crc != actual_crc {
            return Err(LinkSyncError::ChecksumMismatch {
                want: want_crc,
                got: actual_crc,
            });
        }
        let version = u16::from_be_bytes([bytes[4], bytes[5]]);
        if version != target_version {
            return Err(LinkSyncError::InvalidProtocolVersion(version));
        }
        let kind = LinkMessageKind::from_byte(bytes[6])?;
        let session_raw = u64::from_be_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]);
        let sender_raw = u64::from_be_bytes([
            bytes[16], bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22], bytes[23],
        ]);
        let sequence = u32::from_be_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
        let ts_raw = i64::from_be_bytes([
            bytes[28], bytes[29], bytes[30], bytes[31], bytes[32], bytes[33], bytes[34], bytes[35],
        ]);
        let payload = bytes[FRAME_HEADER_BYTES..body_len].to_vec();
        Ok(Self {
            version,
            kind,
            session_id: SessionId::new(session_raw)?,
            sender_id: PeerId::new(sender_raw)?,
            sequence,
            timestamp_us: Micros::new(ts_raw),
            payload,
        })
    }

    pub fn encoded_len(&self) -> usize {
        FRAME_HEADER_BYTES + self.payload.len() + FRAME_FOOTER_BYTES
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncLockState {
    Unlocked,
    Acquiring,
    PhaseLocked,
    Degraded,
}

impl SyncLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::Acquiring => "捕获同步中",
            Self::PhaseLocked => "相位已锁定",
            Self::Degraded => "同步降级",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkEventKind {
    PeerJoined,
    PeerLeft,
    PeerExpired,
    TimelineUpdated,
    QuantumChanged,
    CommandIssued,
    CommandCommitted,
    FrameRejected,
}

impl LinkEventKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PeerJoined => "节点加入",
            Self::PeerLeft => "节点离开",
            Self::PeerExpired => "节点超时",
            Self::TimelineUpdated => "时间线更新",
            Self::QuantumChanged => "量子变更",
            Self::CommandIssued => "起停指令下发",
            Self::CommandCommitted => "起停指令提交",
            Self::FrameRejected => "报文被拒绝",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkEventRecord {
    pub sequence: u64,
    pub timestamp_us: Micros,
    pub kind: LinkEventKind,
    pub peer_id: Option<PeerId>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeerPhaseAlignment {
    pub peer_id: PeerId,
    pub label: String,
    pub local_beat: f64,
    pub remote_beat: f64,
    pub phase_error_beats: f64,
    pub offset_us: i64,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseAlignmentReport {
    pub evaluated_at_us: Micros,
    pub quantum: Quantum,
    pub lock_state: SyncLockState,
    pub max_abs_phase_error: f64,
    pub rms_phase_error: f64,
    pub aligned_count: usize,
    pub drifted_count: usize,
    pub entries: Vec<PeerPhaseAlignment>,
    pub recommendation_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionMetrics {
    pub active_peers: usize,
    pub timeline_revision: u64,
    pub pending_commands: usize,
    pub committed_commands: u64,
    pub expired_peers_total: u64,
    pub rejected_frames_total: u64,
    pub median_rtt_us: Option<i64>,
    pub worst_jitter_us: f64,
    pub lock_state: SyncLockState,
}

#[derive(Debug, Clone)]
pub struct LinkSessionConfig {
    pub local_peer_id: PeerId,
    pub local_label: String,
    pub session_id: SessionId,
    pub quantum: Quantum,
    pub protocol: LinkProtocolSpec,
    pub start_stop_policy: StartStopPolicy,
    pub initial_tempo: TempoBpm,
    pub clock_filter_mode: ClockFilterMode,
    pub clock_window_size: usize,
}

impl LinkSessionConfig {
    pub fn studio_default(
        local_peer_id: PeerId,
        local_label: impl Into<String>,
        session_id: SessionId,
    ) -> Self {
        Self {
            local_peer_id,
            local_label: local_label.into(),
            session_id,
            quantum: Quantum::default_quantum(),
            protocol: LinkProtocolSpec::studio_lan(),
            start_stop_policy: StartStopPolicy::default_policy(),
            initial_tempo: TempoBpm::default_bpm(),
            clock_filter_mode: ClockFilterMode::MedianWindow,
            clock_window_size: DEFAULT_CLOCK_WINDOW_SIZE,
        }
    }

    pub fn validate(&self) -> LinkSyncResult<()> {
        PeerSnapshot::validate_label(&self.local_label)?;
        self.protocol.validate()?;
        self.start_stop_policy.validate()?;
        if self.clock_window_size == 0 || self.clock_window_size > MAX_CLOCK_WINDOW_SIZE {
            return Err(LinkSyncError::InvalidClockWindow(self.clock_window_size));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct LinkSessionCoordinator {
    local_peer_id: PeerId,
    local_label: String,
    session_id: SessionId,
    protocol: LinkProtocolSpec,
    quantum: Quantum,
    timeline: LinkTimeline,
    transport_state: TransportState,
    registry: PeerRegistry,
    estimators: BTreeMap<PeerId, ClockEstimator>,
    clock_filter_mode: ClockFilterMode,
    clock_window_size: usize,
    coordinator: StartStopCoordinator,
    events: Vec<LinkEventRecord>,
    event_seq: u64,
    expired_peers_total: u64,
    rejected_frames_total: u64,
}

impl LinkSessionCoordinator {
    pub fn new(config: LinkSessionConfig, start_time_us: Micros) -> LinkSyncResult<Self> {
        config.validate()?;
        let timeline = LinkTimeline::new(
            TimelineId::new(config.session_id.raw()),
            config.initial_tempo,
            BeatPosition::zero(),
            start_time_us,
            config.local_peer_id,
        );
        let coordinator = StartStopCoordinator::new(config.start_stop_policy)?;
        let registry = PeerRegistry::new(config.session_id, &config.protocol);
        Ok(Self {
            local_peer_id: config.local_peer_id,
            local_label: config.local_label,
            session_id: config.session_id,
            protocol: config.protocol,
            quantum: config.quantum,
            timeline,
            transport_state: TransportState::Stopped,
            registry,
            estimators: BTreeMap::new(),
            clock_filter_mode: config.clock_filter_mode,
            clock_window_size: config.clock_window_size,
            coordinator,
            events: Vec::new(),
            event_seq: 0,
            expired_peers_total: 0,
            rejected_frames_total: 0,
        })
    }

    pub fn local_peer_id(&self) -> PeerId {
        self.local_peer_id
    }

    pub fn local_label(&self) -> &str {
        &self.local_label
    }

    pub fn session_id(&self) -> SessionId {
        self.session_id
    }

    pub fn protocol(&self) -> &LinkProtocolSpec {
        &self.protocol
    }

    pub fn quantum(&self) -> Quantum {
        self.quantum
    }

    pub fn timeline(&self) -> &LinkTimeline {
        &self.timeline
    }

    pub fn transport_state(&self) -> TransportState {
        self.transport_state
    }

    pub fn registry(&self) -> &PeerRegistry {
        &self.registry
    }

    pub fn events(&self) -> &[LinkEventRecord] {
        &self.events
    }

    pub fn clear_events(&mut self) {
        self.events.clear();
    }

    pub fn set_quantum(&mut self, quantum: Quantum, now_us: Micros) {
        self.quantum = quantum;
        self.push_event(
            now_us,
            LinkEventKind::QuantumChanged,
            Some(self.local_peer_id),
            format!("量子拍数更新为 {quantum}"),
        );
    }

    pub fn propose_tempo(
        &mut self,
        new_tempo: TempoBpm,
        now_us: Micros,
        proposer: PeerId,
    ) -> LinkSyncResult<&LinkTimeline> {
        let updated = self.timeline.with_tempo(
            new_tempo,
            now_us,
            proposer,
            self.protocol.max_tempo_delta_percent,
        )?;
        self.timeline = updated;
        self.push_event(
            now_us,
            LinkEventKind::TimelineUpdated,
            Some(proposer),
            format!("速度调整为 {new_tempo}，修订号 {}", self.timeline.revision),
        );
        Ok(&self.timeline)
    }

    pub fn force_beat_at_time(
        &mut self,
        target_beat: BeatPosition,
        now_us: Micros,
        proposer: PeerId,
    ) -> &LinkTimeline {
        self.timeline = self
            .timeline
            .force_beat_at_time(target_beat, now_us, proposer);
        self.push_event(
            now_us,
            LinkEventKind::TimelineUpdated,
            Some(proposer),
            format!("强制对齐拍位至 {target_beat}"),
        );
        &self.timeline
    }

    pub fn request_beat_at_time(
        &mut self,
        target_beat: BeatPosition,
        now_us: Micros,
        proposer: PeerId,
    ) -> LinkSyncResult<&LinkTimeline> {
        let updated =
            self.timeline
                .request_beat_at_time(target_beat, now_us, self.quantum, proposer)?;
        self.timeline = updated;
        self.push_event(
            now_us,
            LinkEventKind::TimelineUpdated,
            Some(proposer),
            format!("量子相位请求对齐至 {target_beat}"),
        );
        Ok(&self.timeline)
    }

    pub fn register_peer(
        &mut self,
        id: PeerId,
        label: impl Into<String>,
        role: PeerRole,
        capabilities: PeerCapabilities,
        now_us: Micros,
    ) -> LinkSyncResult<bool> {
        let snapshot = PeerSnapshot {
            id,
            label: label.into(),
            session_id: self.session_id,
            role,
            health: PeerHealth::Online,
            last_seen_us: now_us,
            joined_at_us: now_us,
            capabilities,
            timeline_revision: self.timeline.revision,
            transport_state: TransportState::Stopped,
            clock_offset_us: 0,
            rtt_us: 0,
            jitter_us: 0.0,
            drift_ppm: 0.0,
            reported_beat: self.timeline.beat_at_time(now_us),
        };
        let is_new = self.registry.upsert(snapshot)?;
        if !self.estimators.contains_key(&id) {
            let est = ClockEstimator::new(self.clock_filter_mode, self.clock_window_size)?;
            self.estimators.insert(id, est);
        }
        if is_new {
            self.push_event(
                now_us,
                LinkEventKind::PeerJoined,
                Some(id),
                format!("新节点加入，角色为 {}", role.label_zh()),
            );
        }
        Ok(is_new)
    }

    pub fn record_peer_clock_sample(
        &mut self,
        peer_id: PeerId,
        sample: ClockSample,
        remote_beat: f64,
        remote_transport: TransportState,
        remote_revision: u64,
    ) -> LinkSyncResult<ClockEstimate> {
        if self.registry.get(peer_id).is_none() {
            return Err(LinkSyncError::PeerNotFound(peer_id.raw()));
        }
        let est = self
            .estimators
            .get_mut(&peer_id)
            .ok_or(LinkSyncError::ClockNotReady(peer_id.raw()))?;
        let estimate = est.push_sample(sample);
        if let Some(peer) = self.registry.get_mut(peer_id) {
            peer.last_seen_us = sample.local_recv_us;
            peer.clock_offset_us = estimate.offset_us;
            peer.rtt_us = estimate.rtt_us;
            peer.jitter_us = estimate.jitter_us;
            peer.drift_ppm = estimate.drift_ppm;
            peer.reported_beat = remote_beat.max(0.0);
            peer.transport_state = remote_transport;
            peer.timeline_revision = remote_revision;
            peer.health = if estimate.health == ClockHealth::Jittery {
                PeerHealth::Degraded
            } else {
                PeerHealth::Online
            };
        }
        Ok(estimate)
    }

    pub fn heartbeat(&mut self, peer_id: PeerId, now_us: Micros) -> LinkSyncResult<()> {
        self.registry.heartbeat(peer_id, now_us)
    }

    pub fn sweep_expired_peers(&mut self, now_us: Micros) -> Vec<PeerId> {
        let expired = self.registry.sweep_expired(now_us);
        for id in &expired {
            self.estimators.remove(id);
            self.expired_peers_total = self.expired_peers_total.saturating_add(1);
            self.push_event(
                now_us,
                LinkEventKind::PeerExpired,
                Some(*id),
                "节点超过心跳超时阈值，已移出活跃列表".to_string(),
            );
        }
        let _ = self
            .coordinator
            .purge_expired(now_us, self.protocol.peer_timeout_us());
        expired
    }

    pub fn ingest_frame(&mut self, bytes: &[u8], now_us: Micros) -> LinkSyncResult<LinkFrame> {
        let frame = match LinkFrame::decode(bytes, self.protocol.version) {
            Ok(f) => f,
            Err(err) => {
                self.rejected_frames_total = self.rejected_frames_total.saturating_add(1);
                self.push_event(
                    now_us,
                    LinkEventKind::FrameRejected,
                    None,
                    format!("拒绝非法报文：{err}"),
                );
                return Err(err);
            }
        };
        if frame.session_id != self.session_id {
            self.rejected_frames_total = self.rejected_frames_total.saturating_add(1);
            self.push_event(
                now_us,
                LinkEventKind::FrameRejected,
                Some(frame.sender_id),
                "拒绝跨会话报文".to_string(),
            );
            return Err(LinkSyncError::SessionMismatch {
                want: self.session_id.raw(),
                got: frame.session_id.raw(),
            });
        }
        if frame.kind == LinkMessageKind::ByeBye {
            self.registry.remove(frame.sender_id);
            self.estimators.remove(&frame.sender_id);
            self.push_event(
                now_us,
                LinkEventKind::PeerLeft,
                Some(frame.sender_id),
                "节点发送离开通知，已注销".to_string(),
            );
        } else if self.registry.get(frame.sender_id).is_some() {
            let _ = self.registry.heartbeat(frame.sender_id, now_us);
        }
        Ok(frame)
    }

    pub fn trigger_start(
        &mut self,
        source_peer: PeerId,
        source_role: PeerRole,
        quantum_aligned: bool,
        now_us: Micros,
    ) -> LinkSyncResult<StartStopCommand> {
        let kind = if quantum_aligned || self.coordinator.policy().auto_align_start_to_quantum {
            StartStopCommandKind::StartAtQuantum
        } else {
            StartStopCommandKind::StartImmediate
        };
        let (target_beat, target_time_us) = if kind.is_quantum_aligned() {
            let b = self.timeline.next_quantum_beat(now_us, self.quantum)?;
            (b, self.timeline.time_at_beat(b))
        } else {
            (
                BeatPosition::new(self.timeline.beat_at_time(now_us))?,
                now_us,
            )
        };
        let cmd = self.coordinator.issue(
            source_peer,
            source_role,
            kind,
            target_beat,
            target_time_us,
            now_us,
        )?;
        if kind.is_quantum_aligned() && self.transport_state == TransportState::Stopped {
            self.transport_state = self
                .transport_state
                .transition(TransportState::ArmedStart)?;
        }
        self.push_event(
            now_us,
            LinkEventKind::CommandIssued,
            Some(source_peer),
            format!("下发{}指令，目标拍位 {target_beat}", kind.label_zh()),
        );
        Ok(cmd)
    }

    pub fn trigger_stop(
        &mut self,
        source_peer: PeerId,
        source_role: PeerRole,
        quantum_aligned: bool,
        now_us: Micros,
    ) -> LinkSyncResult<StartStopCommand> {
        let kind = if quantum_aligned {
            StartStopCommandKind::StopAtQuantum
        } else {
            StartStopCommandKind::StopImmediate
        };
        let (target_beat, target_time_us) = if kind.is_quantum_aligned() {
            let b = self.timeline.next_quantum_beat(now_us, self.quantum)?;
            (b, self.timeline.time_at_beat(b))
        } else {
            (
                BeatPosition::new(self.timeline.beat_at_time(now_us))?,
                now_us,
            )
        };
        let cmd = self.coordinator.issue(
            source_peer,
            source_role,
            kind,
            target_beat,
            target_time_us,
            now_us,
        )?;
        if kind.is_quantum_aligned() && self.transport_state == TransportState::Playing {
            self.transport_state = self.transport_state.transition(TransportState::ArmedStop)?;
        }
        self.push_event(
            now_us,
            LinkEventKind::CommandIssued,
            Some(source_peer),
            format!("下发{}指令，目标拍位 {target_beat}", kind.label_zh()),
        );
        Ok(cmd)
    }

    pub fn acknowledge_command(
        &mut self,
        command_id: u64,
        peer_id: PeerId,
    ) -> LinkSyncResult<bool> {
        self.coordinator.acknowledge(command_id, peer_id)
    }

    pub fn command_has_quorum(&self, command_id: u64) -> LinkSyncResult<bool> {
        let participating = self.registry.participating_count().max(1);
        self.coordinator.has_quorum(command_id, participating)
    }

    pub fn cancel_command(&mut self, command_id: u64) -> LinkSyncResult<StartStopCommand> {
        self.coordinator.cancel(command_id)
    }

    pub fn advance_to_time(&mut self, now_us: Micros) -> Vec<StartStopCommand> {
        let participating = self.registry.participating_count().max(1);
        let committed = self.coordinator.drain_ready(now_us, participating);
        for cmd in &committed {
            let next_state = if cmd.kind.is_start() {
                TransportState::Playing
            } else if cmd.kind.is_stop() {
                TransportState::Stopped
            } else {
                self.transport_state
            };
            if self.transport_state.can_transition_to(next_state) {
                self.transport_state = next_state;
            }
            self.push_event(
                now_us,
                LinkEventKind::CommandCommitted,
                Some(cmd.source_peer),
                format!(
                    "提交{}指令，当前状态 {}",
                    cmd.kind.label_zh(),
                    self.transport_state.label_zh()
                ),
            );
        }
        committed
    }

    pub fn evaluate_session_alignment(
        &self,
        now_us: Micros,
    ) -> LinkSyncResult<PhaseAlignmentReport> {
        let local_beat = self.timeline.beat_at_time(now_us);
        let q = self.quantum.value();
        let local_phase = local_beat.rem_euclid(q);
        let mut entries = Vec::new();
        let mut aligned_count = 0usize;
        let mut drifted_count = 0usize;
        let mut sum_sq = 0.0;
        let mut max_abs = 0.0_f64;

        for (id, peer) in self.registry.iter() {
            if !peer.health.is_participating() {
                continue;
            }
            let remote_phase = peer.reported_beat.rem_euclid(q);
            let mut diff = remote_phase - local_phase;
            if diff > q / 2.0 {
                diff -= q;
            } else if diff < -q / 2.0 {
                diff += q;
            }
            let abs_err = diff.abs();
            let within = abs_err <= self.protocol.phase_tolerance_beats
                && peer.clock_offset_us.abs() <= self.protocol.sync_tolerance_us.saturating_mul(20);
            if within {
                aligned_count += 1;
            } else {
                drifted_count += 1;
            }
            sum_sq += diff * diff;
            if abs_err > max_abs {
                max_abs = abs_err;
            }
            entries.push(PeerPhaseAlignment {
                peer_id: *id,
                label: peer.label.clone(),
                local_beat,
                remote_beat: peer.reported_beat,
                phase_error_beats: diff,
                offset_us: peer.clock_offset_us,
                within_tolerance: within,
            });
        }

        let total = entries.len();
        let rms = if total > 0 {
            (sum_sq / total as f64).sqrt()
        } else {
            0.0
        };
        let lock_state = if total == 0 {
            SyncLockState::Unlocked
        } else if drifted_count == 0 {
            SyncLockState::PhaseLocked
        } else if aligned_count > 0 {
            SyncLockState::Degraded
        } else {
            SyncLockState::Acquiring
        };
        let recommendation_zh = match lock_state {
            SyncLockState::Unlocked => "当前无活跃对端节点，建议检查局域网组播配置".to_string(),
            SyncLockState::PhaseLocked => {
                "全部活跃节点已相位锁定，可直接执行量子起停同步".to_string()
            }
            SyncLockState::Degraded => {
                "部分节点存在相位漂移，建议提高心跳频率或重发相位重同步".to_string()
            }
            SyncLockState::Acquiring => {
                "节点时钟正在收敛，请等待至少 3 次有效采样后再对齐".to_string()
            }
        };
        Ok(PhaseAlignmentReport {
            evaluated_at_us: now_us,
            quantum: self.quantum,
            lock_state,
            max_abs_phase_error: max_abs,
            rms_phase_error: rms,
            aligned_count,
            drifted_count,
            entries,
            recommendation_zh,
        })
    }

    pub fn metrics(&self) -> SessionMetrics {
        let active_peers = self.registry.participating_count();
        let lock_state = if active_peers == 0 {
            SyncLockState::Unlocked
        } else if self.registry.worst_jitter_us() > 15_000.0 {
            SyncLockState::Degraded
        } else {
            SyncLockState::PhaseLocked
        };
        SessionMetrics {
            active_peers,
            timeline_revision: self.timeline.revision,
            pending_commands: self.coordinator.pending_count(),
            committed_commands: self.coordinator.committed_count(),
            expired_peers_total: self.expired_peers_total,
            rejected_frames_total: self.rejected_frames_total,
            median_rtt_us: self.registry.median_rtt_us(),
            worst_jitter_us: self.registry.worst_jitter_us(),
            lock_state,
        }
    }

    pub fn format_report_summary(&self, now_us: Micros) -> LinkSyncResult<String> {
        let report = self.evaluate_session_alignment(now_us)?;
        Ok(format!(
            "会话 {} | 量子 {} | 状态 {} | 对齐 {}/{} | 最大相位误差 {:.4} 拍 | 建议：{}",
            self.session_id,
            report.quantum,
            report.lock_state.label_zh(),
            report.aligned_count,
            report.aligned_count + report.drifted_count,
            report.max_abs_phase_error,
            report.recommendation_zh
        ))
    }

    fn push_event(
        &mut self,
        timestamp_us: Micros,
        kind: LinkEventKind,
        peer_id: Option<PeerId>,
        detail_zh: String,
    ) {
        if self.events.len() >= DEFAULT_MAX_EVENTS {
            self.events.remove(0);
        }
        self.event_seq = self.event_seq.saturating_add(1);
        self.events.push(LinkEventRecord {
            sequence: self.event_seq,
            timestamp_us,
            kind,
            peer_id,
            detail_zh,
        });
    }
}

#[cfg(test)]
mod tests;
