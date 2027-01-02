use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const DEFAULT_LINK_PORT: u16 = 20808;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 999.0;
const DEFAULT_TEMPO_BPM: f64 = 120.0;
const MIN_QUANTUM: f64 = 1.0;
const MAX_QUANTUM: f64 = 64.0;
const DEFAULT_QUANTUM: f64 = 4.0;
const MIN_LATENCY_OFFSET_US: i64 = -500_000;
const MAX_LATENCY_OFFSET_US: i64 = 500_000;
const MICROS_PER_SECOND: f64 = 1_000_000.0;
const MICROS_PER_MINUTE: f64 = 60_000_000.0;
const MAX_NODE_ID_LEN: usize = 64;
const MAX_DISPLAY_NAME_LEN: usize = 96;
const MAX_PEERS_DEFAULT: usize = 64;
const MAX_SNAPSHOTS_DEFAULT: usize = 128;
const MAX_CLOCK_SAMPLES: usize = 32;
const DEFAULT_PEER_TIMEOUT_US: u64 = 5_000_000;
const DEFAULT_HEARTBEAT_INTERVAL_US: u64 = 1_000_000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const WIRE_HEADER_TAG: &str = "ULINK3";

pub type LinkResult<T> = Result<T, LinkSyncError>;

#[derive(Debug, Clone, PartialEq)]
pub enum LinkSyncError {
    EmptyNodeId,
    InvalidNodeId(String),
    EmptySessionId,
    InvalidSessionId(String),
    InvalidDisplayName(String),
    InvalidEndpointHost(String),
    InvalidEndpointPort(u16),
    PeerNotFound(String),
    PeerLimitExceeded(usize),
    InvalidTempo(f64),
    InvalidQuantum(f64),
    InvalidBeatPosition(f64),
    InvalidPhaseOffset { phase: f64, quantum: f64 },
    InvalidLatencyOffset(i64),
    InvalidSampleRate(u32),
    InvalidBufferFrames(u32),
    InvalidAlpha(f64),
    InvalidTolerance(f64),
    ClockRegression { previous_us: u64, observed_us: u64 },
    TimeOverflow,
    StartStopSyncDisabled,
    SessionMergeConflict(String),
    InvalidProtocolVersion { major: u16, minor: u16 },
    MalformedWireFrame(String),
    WireChecksumMismatch { expected: u64, actual: u64 },
    UnknownWireMessageKind(String),
    EngineDisabled,
    InvalidConfig(String),
}

impl fmt::Display for LinkSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNodeId => write!(f, "节点标识不能为空"),
            Self::InvalidNodeId(id) => write!(f, "节点标识格式无效：{id}"),
            Self::EmptySessionId => write!(f, "会话标识不能为空"),
            Self::InvalidSessionId(id) => write!(f, "会话标识格式无效：{id}"),
            Self::InvalidDisplayName(name) => write!(f, "设备显示名称无效：{name}"),
            Self::InvalidEndpointHost(host) => write!(f, "网络端点主机地址无效：{host}"),
            Self::InvalidEndpointPort(port) => write!(f, "网络端点端口无效：{port}"),
            Self::PeerNotFound(id) => write!(f, "未找到指定的对等节点：{id}"),
            Self::PeerLimitExceeded(limit) => write!(f, "对等节点数量超出上限：{limit}"),
            Self::InvalidTempo(bpm) => write!(
                f,
                "速度 BPM 超出有效范围 [{MIN_TEMPO_BPM}, {MAX_TEMPO_BPM}]：{bpm}"
            ),
            Self::InvalidQuantum(q) => write!(
                f,
                "量子节拍数超出有效范围 [{MIN_QUANTUM}, {MAX_QUANTUM}]：{q}"
            ),
            Self::InvalidBeatPosition(beat) => write!(f, "节拍位置不是有效有限数值：{beat}"),
            Self::InvalidPhaseOffset { phase, quantum } => {
                write!(f, "相位 {phase} 超出量子 {quantum}")
            }
            Self::InvalidLatencyOffset(off) => write!(
                f,
                "输出延迟补偿超出范围 [{MIN_LATENCY_OFFSET_US}, {MAX_LATENCY_OFFSET_US}]：{off}"
            ),
            Self::InvalidSampleRate(rate) => write!(f, "音频采样率无效：{rate}"),
            Self::InvalidBufferFrames(frames) => write!(f, "音频缓冲区帧数无效：{frames}"),
            Self::InvalidAlpha(alpha) => {
                write!(f, "插值系数无效：{alpha}")
            }
            Self::InvalidTolerance(tol) => write!(f, "误差容限必须为非负有限数值：{tol}"),
            Self::ClockRegression {
                previous_us,
                observed_us,
            } => write!(
                f,
                "检测到单调时钟倒退：上次时间 {previous_us} 微秒，当前观测 {observed_us} 微秒"
            ),
            Self::TimeOverflow => write!(f, "微秒时间戳计算发生溢出"),
            Self::StartStopSyncDisabled => write!(f, "当前未启用局域网启停状态同步功能"),
            Self::SessionMergeConflict(reason) => write!(f, "会话合并发生冲突：{reason}"),
            Self::InvalidProtocolVersion { major, minor } => {
                write!(f, "协议版本不支持：{major}.{minor}")
            }
            Self::MalformedWireFrame(reason) => write!(f, "协议报文格式错误：{reason}"),
            Self::WireChecksumMismatch { expected, actual } => write!(
                f,
                "协议报文校验和不匹配：期望 {expected:#x}，实际 {actual:#x}"
            ),
            Self::UnknownWireMessageKind(kind) => write!(f, "未知的协议报文类型：{kind}"),
            Self::EngineDisabled => write!(f, "Link 同步引擎当前处于禁用状态"),
            Self::InvalidConfig(reason) => write!(f, "同步引擎配置参数无效：{reason}"),
        }
    }
}

impl Error for LinkSyncError {}

fn is_valid_id(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= MAX_NODE_ID_LEN
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

fn fnv1a_hash(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash = (hash ^ u64::from(*byte)).wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn positive_rem(value: f64, modulus: f64) -> f64 {
    let rem = value % modulus;
    if rem < 0.0 {
        let adjusted = rem + modulus;
        if adjusted >= modulus { 0.0 } else { adjusted }
    } else if rem >= modulus {
        0.0
    } else {
        rem
    }
}

fn parse_field<T: std::str::FromStr>(raw: &str, msg: &str) -> LinkResult<T> {
    raw.parse::<T>()
        .map_err(|_| LinkSyncError::MalformedWireFrame(String::from(msg)))
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LinkNodeId(String);

impl LinkNodeId {
    pub fn new(raw: impl Into<String>) -> LinkResult<Self> {
        let v = raw.into();
        if v.is_empty() {
            return Err(LinkSyncError::EmptyNodeId);
        }
        if !is_valid_id(&v) {
            return Err(LinkSyncError::InvalidNodeId(v));
        }
        Ok(Self(v))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LinkNodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LinkSessionId(String);

impl LinkSessionId {
    pub fn new(raw: impl Into<String>) -> LinkResult<Self> {
        let v = raw.into();
        if v.is_empty() {
            return Err(LinkSyncError::EmptySessionId);
        }
        if !is_valid_id(&v) {
            return Err(LinkSyncError::InvalidSessionId(v));
        }
        Ok(Self(v))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LinkSessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LinkEndpoint {
    pub host: String,
    pub port: u16,
}

impl LinkEndpoint {
    pub fn new(host: impl Into<String>, port: u16) -> LinkResult<Self> {
        let v = host.into();
        if v.is_empty() || v.len() > 128 || v.bytes().any(|b| b.is_ascii_whitespace()) {
            return Err(LinkSyncError::InvalidEndpointHost(v));
        }
        if port == 0 {
            return Err(LinkSyncError::InvalidEndpointPort(port));
        }
        Ok(Self { host: v, port })
    }
    pub fn default_multicast() -> Self {
        Self {
            host: String::from("224.76.78.75"),
            port: DEFAULT_LINK_PORT,
        }
    }
    pub fn format_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct TempoBpm(f64);

impl TempoBpm {
    pub fn new(value: f64) -> LinkResult<Self> {
        if !value.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&value) {
            return Err(LinkSyncError::InvalidTempo(value));
        }
        Ok(Self(value))
    }
    pub fn default_tempo() -> Self {
        Self(DEFAULT_TEMPO_BPM)
    }
    pub fn get(self) -> f64 {
        self.0
    }
    pub fn beat_duration_us(self) -> f64 {
        MICROS_PER_MINUTE / self.0
    }
    pub fn clamped_adjust(self, delta: f64) -> LinkResult<Self> {
        if !delta.is_finite() {
            return Err(LinkSyncError::InvalidTempo(delta));
        }
        Ok(Self((self.0 + delta).clamp(MIN_TEMPO_BPM, MAX_TEMPO_BPM)))
    }
    pub fn ratio_to(self, other: Self) -> f64 {
        self.0 / other.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Quantum(f64);

impl Quantum {
    pub fn new(value: f64) -> LinkResult<Self> {
        if !value.is_finite() || !(MIN_QUANTUM..=MAX_QUANTUM).contains(&value) {
            return Err(LinkSyncError::InvalidQuantum(value));
        }
        Ok(Self(value))
    }
    pub fn default_four_four() -> Self {
        Self(DEFAULT_QUANTUM)
    }
    pub fn get(self) -> f64 {
        self.0
    }
    pub fn normalize_phase(self, beat: f64) -> LinkResult<PhaseOffset> {
        if !beat.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition(beat));
        }
        Ok(PhaseOffset {
            value: positive_rem(beat, self.0),
            quantum: self.0,
        })
    }
    pub fn bar_index(self, beat: f64) -> LinkResult<i64> {
        if !beat.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition(beat));
        }
        Ok((beat / self.0).floor() as i64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct PhaseOffset {
    value: f64,
    quantum: f64,
}

impl PhaseOffset {
    pub fn new(value: f64, quantum: Quantum) -> LinkResult<Self> {
        let q = quantum.get();
        if !value.is_finite() || value < 0.0 || value >= q {
            return Err(LinkSyncError::InvalidPhaseOffset {
                phase: value,
                quantum: q,
            });
        }
        Ok(Self { value, quantum: q })
    }
    pub fn value(self) -> f64 {
        self.value
    }
    pub fn fraction(self) -> f64 {
        self.value / self.quantum
    }
    pub fn distance_forward_to(self, target: f64) -> LinkResult<f64> {
        if !target.is_finite() || target < 0.0 || target >= self.quantum {
            return Err(LinkSyncError::InvalidPhaseOffset {
                phase: target,
                quantum: self.quantum,
            });
        }
        Ok(positive_rem(target - self.value, self.quantum))
    }
    pub fn signed_error_from(self, target: f64) -> LinkResult<f64> {
        if !target.is_finite() || target < 0.0 || target >= self.quantum {
            return Err(LinkSyncError::InvalidPhaseOffset {
                phase: target,
                quantum: self.quantum,
            });
        }
        let mut diff = self.value - target;
        let half = self.quantum * 0.5;
        if diff > half {
            diff -= self.quantum;
        } else if diff < -half {
            diff += self.quantum;
        }
        Ok(diff)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LatencyOffsetMicros(i64);

impl LatencyOffsetMicros {
    pub fn new(value: i64) -> LinkResult<Self> {
        if !(MIN_LATENCY_OFFSET_US..=MAX_LATENCY_OFFSET_US).contains(&value) {
            return Err(LinkSyncError::InvalidLatencyOffset(value));
        }
        Ok(Self(value))
    }
    pub fn zero() -> Self {
        Self(0)
    }
    pub fn get(self) -> i64 {
        self.0
    }
    pub fn as_millis_f64(self) -> f64 {
        (self.0 as f64) / 1000.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LinkProtocolVersion {
    major: u16,
    minor: u16,
}

impl LinkProtocolVersion {
    pub fn new(major: u16, minor: u16) -> LinkResult<Self> {
        if major == 0 {
            return Err(LinkSyncError::InvalidProtocolVersion { major, minor });
        }
        Ok(Self { major, minor })
    }
    pub fn current() -> Self {
        Self { major: 3, minor: 1 }
    }
    pub fn major(self) -> u16 {
        self.major
    }
    pub fn minor(self) -> u16 {
        self.minor
    }
    pub fn is_compatible_with(self, other: Self) -> bool {
        self.major == other.major
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkDiscoveryRole {
    Coordinator,
    Participant,
    Observer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportState {
    Stopped,
    PendingStart,
    Playing,
    PendingStop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizeAlignmentMode {
    Immediate,
    NextBeat,
    NextQuantum,
    NextBarMultiple(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockGuardPolicy {
    StrictReject,
    ClampMonotonic,
    SmoothVirtualOffset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockSyncQuality {
    Excellent,
    Good,
    Fair,
    Degraded,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkTimeline {
    tempo: TempoBpm,
    beat_origin: f64,
    time_origin_us: u64,
    revision: u64,
}

impl LinkTimeline {
    pub fn new(tempo: TempoBpm, beat_origin: f64, time_origin_us: u64) -> LinkResult<Self> {
        if !beat_origin.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition(beat_origin));
        }
        Ok(Self {
            tempo,
            beat_origin,
            time_origin_us,
            revision: 1,
        })
    }
    pub fn with_revision(mut self, revision: u64) -> Self {
        self.revision = revision;
        self
    }
    pub fn tempo(&self) -> TempoBpm {
        self.tempo
    }
    pub fn beat_origin(&self) -> f64 {
        self.beat_origin
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn beat_duration_us(&self) -> f64 {
        self.tempo.beat_duration_us()
    }

    pub fn beat_at_time(&self, time_us: u64) -> LinkResult<f64> {
        let delta = if time_us >= self.time_origin_us {
            (time_us - self.time_origin_us) as f64
        } else {
            -((self.time_origin_us - time_us) as f64)
        };
        let beat = self.beat_origin + delta / self.beat_duration_us();
        if !beat.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition(beat));
        }
        Ok(beat)
    }

    pub fn time_at_beat(&self, beat: f64) -> LinkResult<u64> {
        if !beat.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition(beat));
        }
        let delta = (beat - self.beat_origin) * self.beat_duration_us();
        if !delta.is_finite() {
            return Err(LinkSyncError::TimeOverflow);
        }
        let rounded = delta.round();
        if rounded >= 0.0 {
            self.time_origin_us
                .checked_add(rounded as u64)
                .ok_or(LinkSyncError::TimeOverflow)
        } else {
            self.time_origin_us
                .checked_sub((-rounded) as u64)
                .ok_or(LinkSyncError::TimeOverflow)
        }
    }

    pub fn phase_at_time(&self, time_us: u64, quantum: Quantum) -> LinkResult<PhaseOffset> {
        quantum.normalize_phase(self.beat_at_time(time_us)?)
    }

    pub fn time_at_next_beat(&self, time_us: u64) -> LinkResult<u64> {
        self.time_at_beat((self.beat_at_time(time_us)? + 1e-9).ceil())
    }

    pub fn time_at_next_quantum(&self, time_us: u64, quantum: Quantum) -> LinkResult<u64> {
        let q = quantum.get();
        self.time_at_beat(((self.beat_at_time(time_us)? / q) + 1e-9).ceil() * q)
    }

    pub fn time_at_next_bar_multiple(
        &self,
        time_us: u64,
        q: Quantum,
        mult: u32,
    ) -> LinkResult<u64> {
        let span = q.get() * (mult.max(1) as f64);
        self.time_at_beat(((self.beat_at_time(time_us)? / span) + 1e-9).ceil() * span)
    }

    pub fn time_at_phase(&self, target: f64, after_us: u64, q: Quantum) -> LinkResult<u64> {
        let cur_phase = self.phase_at_time(after_us, q)?;
        let delta = cur_phase.distance_forward_to(target)?;
        self.time_at_beat(self.beat_at_time(after_us)? + delta)
    }

    pub fn rebase_at_time(&self, new_tempo: TempoBpm, anchor_us: u64) -> LinkResult<Self> {
        let anchor_beat = self.beat_at_time(anchor_us)?;
        Ok(Self {
            tempo: new_tempo,
            beat_origin: anchor_beat,
            time_origin_us: anchor_us,
            revision: self.revision.saturating_add(1),
        })
    }

    pub fn request_beat_at_time(&self, desired: f64, time_us: u64, q: Quantum) -> LinkResult<Self> {
        if !desired.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition(desired));
        }
        let cur = self.phase_at_time(time_us, q)?;
        let dst = q.normalize_phase(desired)?;
        let diff = dst.signed_error_from(cur.value())?;
        Ok(Self {
            tempo: self.tempo,
            beat_origin: self.beat_at_time(time_us)? + diff,
            time_origin_us: time_us,
            revision: self.revision.saturating_add(1),
        })
    }

    pub fn force_beat_at_time(&self, desired: f64, time_us: u64) -> LinkResult<Self> {
        if !desired.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition(desired));
        }
        Ok(Self {
            tempo: self.tempo,
            beat_origin: desired,
            time_origin_us: time_us,
            revision: self.revision.saturating_add(1),
        })
    }

    pub fn is_compatible_with(&self, other: &Self, sample_us: u64, tol: f64) -> LinkResult<bool> {
        if !tol.is_finite() || tol < 0.0 {
            return Err(LinkSyncError::InvalidTolerance(tol));
        }
        let drift = (other.beat_at_time(sample_us)? - self.beat_at_time(sample_us)?).abs();
        Ok(drift <= tol && (self.tempo.get() - other.tempo.get()).abs() <= 0.05)
    }

    pub fn interpolate_towards(
        &self,
        target: &Self,
        alpha: f64,
        anchor_us: u64,
    ) -> LinkResult<Self> {
        if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
            return Err(LinkSyncError::InvalidAlpha(alpha));
        }
        let lb = self.beat_at_time(anchor_us)?;
        let tb = target.beat_at_time(anchor_us)?;
        let bpm = self.tempo.get() + (target.tempo.get() - self.tempo.get()) * alpha;
        Ok(Self {
            tempo: TempoBpm::new(bpm)?,
            beat_origin: lb + (tb - lb) * alpha,
            time_origin_us: anchor_us,
            revision: self.revision.max(target.revision).saturating_add(1),
        })
    }

    pub fn resolve_alignment_time(
        &self,
        now_us: u64,
        q: Quantum,
        mode: QuantizeAlignmentMode,
    ) -> LinkResult<u64> {
        match mode {
            QuantizeAlignmentMode::Immediate => Ok(now_us),
            QuantizeAlignmentMode::NextBeat => self.time_at_next_beat(now_us),
            QuantizeAlignmentMode::NextQuantum => self.time_at_next_quantum(now_us, q),
            QuantizeAlignmentMode::NextBarMultiple(m) => {
                self.time_at_next_bar_multiple(now_us, q, m)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkStartStopState {
    is_playing: bool,
    transition_time_us: u64,
    revision: u64,
    changed_by: LinkNodeId,
}

impl LinkStartStopState {
    pub fn new_stopped(changed_by: LinkNodeId, t: u64) -> Self {
        Self {
            is_playing: false,
            transition_time_us: t,
            revision: 0,
            changed_by,
        }
    }
    pub fn new_playing(changed_by: LinkNodeId, t: u64, rev: u64) -> Self {
        Self {
            is_playing: true,
            transition_time_us: t,
            revision: rev,
            changed_by,
        }
    }
    pub fn is_playing(&self) -> bool {
        self.is_playing
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn changed_by(&self) -> &LinkNodeId {
        &self.changed_by
    }
    pub fn schedule_transition(&self, is_playing: bool, t: u64, by: LinkNodeId) -> Self {
        Self {
            is_playing,
            transition_time_us: t,
            revision: self.revision.saturating_add(1),
            changed_by: by,
        }
    }
    pub fn is_newer_than(&self, other: &Self) -> bool {
        if self.revision != other.revision {
            return self.revision > other.revision;
        }
        if self.transition_time_us != other.transition_time_us {
            return self.transition_time_us > other.transition_time_us;
        }
        self.changed_by.as_str() < other.changed_by.as_str()
    }
    pub fn merge_with(&self, incoming: &Self) -> (Self, bool) {
        if incoming.is_newer_than(self) {
            (incoming.clone(), true)
        } else {
            (self.clone(), false)
        }
    }
    pub fn effective_state_at(&self, now_us: u64) -> TransportState {
        match (self.is_playing, now_us < self.transition_time_us) {
            (true, true) => TransportState::PendingStart,
            (true, false) => TransportState::Playing,
            (false, true) => TransportState::PendingStop,
            (false, false) => TransportState::Stopped,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkPeerRecord {
    pub session_id: LinkSessionId,
    pub timeline: LinkTimeline,
    pub last_seen_us: u64,
    pub rtt_us: u64,
    pub jitter_us: u64,
    pub packets_received: u64,
    pub packets_dropped: u64,
    pub alive: bool,
}

impl LinkPeerRecord {
    pub fn packet_loss_ratio(&self) -> f64 {
        let total = self.packets_received.saturating_add(self.packets_dropped);
        if total == 0 {
            0.0
        } else {
            (self.packets_dropped as f64) / (total as f64)
        }
    }
    pub fn sync_quality(&self) -> ClockSyncQuality {
        let loss = self.packet_loss_ratio();
        if self.rtt_us <= 2_000 && self.jitter_us <= 500 && loss <= 0.01 {
            ClockSyncQuality::Excellent
        } else if self.rtt_us <= 8_000 && self.jitter_us <= 2_000 && loss <= 0.05 {
            ClockSyncQuality::Good
        } else if self.rtt_us <= 25_000 && self.jitter_us <= 8_000 && loss <= 0.15 {
            ClockSyncQuality::Fair
        } else {
            ClockSyncQuality::Degraded
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkPeerAnnounce {
    pub node_id: LinkNodeId,
    pub display_name: String,
    pub session_id: LinkSessionId,
    pub role: LinkDiscoveryRole,
    pub protocol_version: LinkProtocolVersion,
    pub timeline: LinkTimeline,
    pub start_stop: LinkStartStopState,
    pub rtt_us: u64,
}

#[derive(Debug, Clone)]
pub struct LinkPeerRegistry {
    peers: BTreeMap<LinkNodeId, LinkPeerRecord>,
    max_peers: usize,
}

impl LinkPeerRegistry {
    pub fn new(max_peers: usize) -> LinkResult<Self> {
        if max_peers == 0 {
            return Err(LinkSyncError::InvalidConfig(String::from(
                "对等节点上限必须大于 0",
            )));
        }
        Ok(Self {
            peers: BTreeMap::new(),
            max_peers,
        })
    }
    pub fn len(&self) -> usize {
        self.peers.len()
    }
    pub fn is_empty(&self) -> bool {
        self.peers.is_empty()
    }
    pub fn alive_count(&self) -> usize {
        self.peers.values().filter(|p| p.alive).count()
    }
    pub fn get_peer(&self, id: &LinkNodeId) -> Option<&LinkPeerRecord> {
        self.peers.get(id)
    }

    pub fn upsert_announce(
        &mut self,
        a: LinkPeerAnnounce,
        now_us: u64,
    ) -> LinkResult<LinkPeerRecord> {
        if a.display_name.is_empty() || a.display_name.len() > MAX_DISPLAY_NAME_LEN {
            return Err(LinkSyncError::InvalidDisplayName(a.display_name));
        }
        if !self.peers.contains_key(&a.node_id) && self.peers.len() >= self.max_peers {
            return Err(LinkSyncError::PeerLimitExceeded(self.max_peers));
        }
        let (jitter_us, packets_received, packets_dropped) = match self.peers.get(&a.node_id) {
            Some(prev) => (
                (prev
                    .jitter_us
                    .saturating_mul(3)
                    .saturating_add(a.rtt_us.abs_diff(prev.rtt_us)))
                    / 4,
                prev.packets_received.saturating_add(1),
                prev.packets_dropped,
            ),
            None => (0, 1, 0),
        };
        let rec = LinkPeerRecord {
            session_id: a.session_id,
            timeline: a.timeline,
            last_seen_us: now_us,
            rtt_us: a.rtt_us,
            jitter_us,
            packets_received,
            packets_dropped,
            alive: true,
        };
        self.peers.insert(a.node_id, rec.clone());
        Ok(rec)
    }

    pub fn record_heartbeat(
        &mut self,
        id: &LinkNodeId,
        now_us: u64,
        rtt_us: u64,
        _offset_us: i64,
    ) -> LinkResult<()> {
        let p = self
            .peers
            .get_mut(id)
            .ok_or_else(|| LinkSyncError::PeerNotFound(id.as_str().to_owned()))?;
        p.jitter_us = (p
            .jitter_us
            .saturating_mul(3)
            .saturating_add(rtt_us.abs_diff(p.rtt_us)))
            / 4;
        p.rtt_us = rtt_us;
        p.last_seen_us = now_us;
        p.packets_received = p.packets_received.saturating_add(1);
        p.alive = true;
        Ok(())
    }

    pub fn record_dropped_packet(&mut self, id: &LinkNodeId) -> LinkResult<()> {
        let p = self
            .peers
            .get_mut(id)
            .ok_or_else(|| LinkSyncError::PeerNotFound(id.as_str().to_owned()))?;
        p.packets_dropped = p.packets_dropped.saturating_add(1);
        Ok(())
    }

    pub fn evict_stale_peers(&mut self, now_us: u64, timeout_us: u64) -> Vec<LinkNodeId> {
        let mut stale = Vec::new();
        for (id, p) in &mut self.peers {
            if p.alive && now_us.saturating_sub(p.last_seen_us) > timeout_us {
                p.alive = false;
                stale.push(id.clone());
            }
        }
        stale
    }

    pub fn purge_dead_peers(&mut self) -> usize {
        let before = self.peers.len();
        self.peers.retain(|_, p| p.alive);
        before.saturating_sub(self.peers.len())
    }

    pub fn peers_in_session(&self, sid: &LinkSessionId) -> Vec<&LinkPeerRecord> {
        self.peers
            .values()
            .filter(|p| p.alive && &p.session_id == sid)
            .collect()
    }

    pub fn reassign_session(
        &mut self,
        from: &LinkSessionId,
        to: &LinkSessionId,
        tl: &LinkTimeline,
    ) -> Vec<LinkNodeId> {
        let mut moved = Vec::new();
        for (id, p) in &mut self.peers {
            if p.alive && &p.session_id == from {
                p.session_id = to.clone();
                p.timeline = tl.clone();
                moved.push(id.clone());
            }
        }
        moved
    }

    pub fn median_rtt_us(&self) -> u64 {
        let mut s: Vec<u64> = self
            .peers
            .values()
            .filter(|p| p.alive)
            .map(|p| p.rtt_us)
            .collect();
        if s.is_empty() {
            return 0;
        }
        s.sort_unstable();
        let m = s.len() / 2;
        if s.len() % 2 == 1 {
            s[m]
        } else {
            (s[m - 1].saturating_add(s[m])) / 2
        }
    }

    pub fn clock_quality_histogram(&self) -> BTreeMap<String, usize> {
        let mut map = BTreeMap::from([
            (String::from("极佳"), 0),
            (String::from("良好"), 0),
            (String::from("一般"), 0),
            (String::from("降级"), 0),
        ]);
        for p in self.peers.values().filter(|p| p.alive) {
            let k = match p.sync_quality() {
                ClockSyncQuality::Excellent => "极佳",
                ClockSyncQuality::Good => "良好",
                ClockSyncQuality::Fair => "一般",
                ClockSyncQuality::Degraded => "降级",
            };
            if let Some(c) = map.get_mut(k) {
                *c += 1;
            }
        }
        map
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkSessionSnapshot {
    pub session_id: LinkSessionId,
    pub peer_count: usize,
    pub timeline: LinkTimeline,
    pub start_stop: LinkStartStopState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionMergeReceipt {
    pub winning_session: LinkSessionId,
    pub absorbed_session: LinkSessionId,
    pub adopted_timeline: LinkTimeline,
    pub tempo_delta_bpm: f64,
    pub beat_delta: f64,
    pub start_stop_updated: bool,
}

pub struct LinkSessionMerger;

impl LinkSessionMerger {
    pub fn select_winner(
        local: &LinkSessionSnapshot,
        remote: &LinkSessionSnapshot,
    ) -> LinkResult<bool> {
        if local.session_id == remote.session_id {
            return Err(LinkSyncError::SessionMergeConflict(String::from(
                "不能合并相同的会话标识",
            )));
        }
        if remote.peer_count != local.peer_count {
            return Ok(remote.peer_count > local.peer_count);
        }
        if remote.timeline.revision() != local.timeline.revision() {
            return Ok(remote.timeline.revision() > local.timeline.revision());
        }
        Ok(remote.session_id < local.session_id)
    }

    pub fn plan_merge(
        local: &LinkSessionSnapshot,
        remote: &LinkSessionSnapshot,
        registry: &mut LinkPeerRegistry,
        merge_us: u64,
    ) -> LinkResult<SessionMergeReceipt> {
        let (winner, loser) = if Self::select_winner(local, remote)? {
            (remote, local)
        } else {
            (local, remote)
        };
        let beat_delta =
            winner.timeline.beat_at_time(merge_us)? - local.timeline.beat_at_time(merge_us)?;
        let (_, start_stop_updated) = local.start_stop.merge_with(&remote.start_stop);
        let _ = registry.reassign_session(&loser.session_id, &winner.session_id, &winner.timeline);
        Ok(SessionMergeReceipt {
            winning_session: winner.session_id.clone(),
            absorbed_session: loser.session_id.clone(),
            adopted_timeline: winner.timeline.clone(),
            tempo_delta_bpm: winner.timeline.tempo().get() - local.timeline.tempo().get(),
            beat_delta,
            start_stop_updated,
        })
    }
}

#[derive(Debug, Clone)]
pub struct MonotonicClockGuard {
    policy: ClockGuardPolicy,
    last_raw_us: u64,
    last_monotonic_us: u64,
    virtual_offset_us: u64,
    backward_jump_count: u64,
    max_backward_jump_us: u64,
    samples: Vec<(u64, u64)>,
}

impl MonotonicClockGuard {
    pub fn new(policy: ClockGuardPolicy, init_us: u64) -> Self {
        Self {
            policy,
            last_raw_us: init_us,
            last_monotonic_us: init_us,
            virtual_offset_us: 0,
            backward_jump_count: 0,
            max_backward_jump_us: 0,
            samples: vec![(init_us, init_us)],
        }
    }
    pub fn last_monotonic_us(&self) -> u64 {
        self.last_monotonic_us
    }
    pub fn virtual_offset_us(&self) -> u64 {
        self.virtual_offset_us
    }
    pub fn backward_jump_count(&self) -> u64 {
        self.backward_jump_count
    }
    pub fn max_backward_jump_us(&self) -> u64 {
        self.max_backward_jump_us
    }

    pub fn advance(&mut self, raw_us: u64) -> LinkResult<u64> {
        let next = if raw_us < self.last_raw_us {
            let jump = self.last_raw_us - raw_us;
            self.backward_jump_count = self.backward_jump_count.saturating_add(1);
            self.max_backward_jump_us = self.max_backward_jump_us.max(jump);
            match self.policy {
                ClockGuardPolicy::StrictReject => {
                    return Err(LinkSyncError::ClockRegression {
                        previous_us: self.last_raw_us,
                        observed_us: raw_us,
                    });
                }
                ClockGuardPolicy::ClampMonotonic => self.last_monotonic_us,
                ClockGuardPolicy::SmoothVirtualOffset => {
                    self.virtual_offset_us = self.virtual_offset_us.saturating_add(jump);
                    raw_us.saturating_add(self.virtual_offset_us)
                }
            }
        } else {
            raw_us
                .saturating_add(self.virtual_offset_us)
                .max(self.last_monotonic_us)
        };
        self.last_raw_us = raw_us;
        self.last_monotonic_us = next;
        if self.samples.len() >= MAX_CLOCK_SAMPLES {
            self.samples.remove(0);
        }
        self.samples.push((raw_us, next));
        Ok(next)
    }

    pub fn estimate_drift_ppm(&self) -> f64 {
        let (Some(first), Some(last)) = (self.samples.first(), self.samples.last()) else {
            return 0.0;
        };
        let raw_span = last.0 as f64 - first.0 as f64;
        if self.samples.len() < 2 || raw_span.abs() < 1.0 {
            return 0.0;
        }
        ((last.1 as f64 - first.1 as f64 - raw_span) / raw_span) * 1_000_000.0
    }

    pub fn reset_to(&mut self, base_us: u64) {
        self.last_raw_us = base_us;
        self.last_monotonic_us = base_us;
        self.virtual_offset_us = 0;
        self.samples = vec![(base_us, base_us)];
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantumCrossingEvent {
    pub frame_offset: u32,
    pub event_time_us: u64,
    pub beat_index: i64,
    pub bar_index: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioSliceSyncFrame {
    pub frame_count: u32,
    pub sample_rate_hz: u32,
    pub start_beat: f64,
    pub end_beat: f64,
    pub crossings: Vec<QuantumCrossingEvent>,
}

#[derive(Debug, Clone)]
pub struct LatencyCompensator {
    output_offset: LatencyOffsetMicros,
    sample_rate_hz: u32,
    driver_jitter_margin_us: u64,
}

impl LatencyCompensator {
    pub fn new(
        offset: LatencyOffsetMicros,
        rate_hz: u32,
        frames: u32,
        jitter_us: u64,
    ) -> LinkResult<Self> {
        if !(8_000..=384_000).contains(&rate_hz) {
            return Err(LinkSyncError::InvalidSampleRate(rate_hz));
        }
        if !(16..=8_192).contains(&frames) {
            return Err(LinkSyncError::InvalidBufferFrames(frames));
        }
        Ok(Self {
            output_offset: offset,
            sample_rate_hz: rate_hz,
            driver_jitter_margin_us: jitter_us,
        })
    }
    pub fn output_offset(&self) -> LatencyOffsetMicros {
        self.output_offset
    }
    pub fn set_output_offset(&mut self, offset: LatencyOffsetMicros) {
        self.output_offset = offset;
    }
    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }
    pub fn total_compensation_us(&self) -> i64 {
        self.output_offset
            .get()
            .saturating_add(self.driver_jitter_margin_us as i64)
    }
    pub fn callback_to_audible_time_us(&self, cb_us: u64) -> LinkResult<u64> {
        let c = self.total_compensation_us();
        if c >= 0 {
            cb_us
                .checked_add(c as u64)
                .ok_or(LinkSyncError::TimeOverflow)
        } else {
            Ok(cb_us.saturating_sub((-c) as u64))
        }
    }
    pub fn audible_to_callback_time_us(&self, aud_us: u64) -> LinkResult<u64> {
        let c = self.total_compensation_us();
        if c >= 0 {
            Ok(aud_us.saturating_sub(c as u64))
        } else {
            aud_us
                .checked_add((-c) as u64)
                .ok_or(LinkSyncError::TimeOverflow)
        }
    }
    pub fn frames_to_micros(&self, frames: u32) -> u64 {
        ((frames as f64) / (self.sample_rate_hz as f64) * MICROS_PER_SECOND).round() as u64
    }
    pub fn micros_to_frames(&self, us: u64) -> u32 {
        ((us as f64) / MICROS_PER_SECOND * (self.sample_rate_hz as f64))
            .round()
            .max(0.0) as u32
    }
    pub fn detect_quantum_crossings(
        &self,
        tl: &LinkTimeline,
        q: Quantum,
        cb_us: u64,
        frames: u32,
    ) -> LinkResult<Vec<QuantumCrossingEvent>> {
        if frames == 0 {
            return Err(LinkSyncError::InvalidBufferFrames(frames));
        }
        let start_us = self.callback_to_audible_time_us(cb_us)?;
        let end_us = start_us
            .checked_add(self.frames_to_micros(frames))
            .ok_or(LinkSyncError::TimeOverflow)?;
        let qv = q.get();
        let first = (tl.beat_at_time(start_us)? / qv).ceil() as i64;
        let last = (tl.beat_at_time(end_us)? / qv).floor() as i64;
        let mut out = Vec::new();
        for bar in first..=last {
            let beat = (bar as f64) * qv;
            let event_time_us = tl.time_at_beat(beat)?;
            if event_time_us >= start_us && event_time_us < end_us {
                out.push(QuantumCrossingEvent {
                    frame_offset: self
                        .micros_to_frames(event_time_us - start_us)
                        .min(frames - 1),
                    event_time_us,
                    beat_index: beat.round() as i64,
                    bar_index: bar,
                });
            }
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LinkWireKind {
    Ping,
    Pong,
    Alive,
    Bye,
    TimelineUpdate,
    StartStopUpdate,
    SessionMergeNotice,
}

impl LinkWireKind {
    pub fn as_tag(&self) -> &'static str {
        match self {
            Self::Ping => "PING",
            Self::Pong => "PONG",
            Self::Alive => "ALIVE",
            Self::Bye => "BYE",
            Self::TimelineUpdate => "TL_UPD",
            Self::StartStopUpdate => "SS_UPD",
            Self::SessionMergeNotice => "S_MERGE",
        }
    }
    pub fn from_tag(tag: &str) -> LinkResult<Self> {
        match tag {
            "PING" => Ok(Self::Ping),
            "PONG" => Ok(Self::Pong),
            "ALIVE" => Ok(Self::Alive),
            "BYE" => Ok(Self::Bye),
            "TL_UPD" => Ok(Self::TimelineUpdate),
            "SS_UPD" => Ok(Self::StartStopUpdate),
            "S_MERGE" => Ok(Self::SessionMergeNotice),
            other => Err(LinkSyncError::UnknownWireMessageKind(other.to_owned())),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkWireMessage {
    pub version: LinkProtocolVersion,
    pub kind: LinkWireKind,
    pub sender: LinkNodeId,
    pub session_id: LinkSessionId,
    pub timestamp_us: u64,
    pub tempo_bpm: f64,
    pub beat_origin: f64,
    pub quantum: f64,
    pub is_playing: bool,
    pub revision: u64,
}

pub struct LinkFrameCodec;

impl LinkFrameCodec {
    pub fn encode(m: &LinkWireMessage) -> LinkResult<String> {
        let _ = TempoBpm::new(m.tempo_bpm)?;
        let _ = Quantum::new(m.quantum)?;
        if !m.beat_origin.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition(m.beat_origin));
        }
        let body = format!(
            "{}|{}.{}|{}|{}|{}|{}|{:.6}|{:.6}|{:.6}|{}|{}",
            WIRE_HEADER_TAG,
            m.version.major(),
            m.version.minor(),
            m.kind.as_tag(),
            m.sender.as_str(),
            m.session_id.as_str(),
            m.timestamp_us,
            m.tempo_bpm,
            m.beat_origin,
            m.quantum,
            if m.is_playing { 1 } else { 0 },
            m.revision
        );
        Ok(format!("{body}|{:016x}", fnv1a_hash(body.as_bytes())))
    }

    pub fn decode(frame: &str) -> LinkResult<LinkWireMessage> {
        let p: Vec<&str> = frame.split('|').collect();
        if p.len() != 12 {
            return Err(LinkSyncError::MalformedWireFrame(format!(
                "期望 12 个字段，实际收到 {}",
                p.len()
            )));
        }
        if p[0] != WIRE_HEADER_TAG {
            return Err(LinkSyncError::MalformedWireFrame(String::from(
                "报文头部标识不匹配",
            )));
        }
        let sep = frame
            .rfind('|')
            .ok_or_else(|| LinkSyncError::MalformedWireFrame(String::from("缺少校验分隔符")))?;
        let expected = u64::from_str_radix(p[11], 16)
            .map_err(|_| LinkSyncError::MalformedWireFrame(String::from("校验和字段无效")))?;
        let actual = fnv1a_hash(frame[..sep].as_bytes());
        if expected != actual {
            return Err(LinkSyncError::WireChecksumMismatch { expected, actual });
        }
        let vp: Vec<&str> = p[1].split('.').collect();
        if vp.len() != 2 {
            return Err(LinkSyncError::MalformedWireFrame(String::from(
                "版本号格式无效",
            )));
        }
        let tempo_bpm = parse_field::<f64>(p[6], "速度字段无效")?;
        let beat_origin = parse_field::<f64>(p[7], "节拍原点字段无效")?;
        let quantum = parse_field::<f64>(p[8], "量子字段无效")?;
        let _ = TempoBpm::new(tempo_bpm)?;
        let _ = Quantum::new(quantum)?;
        if !beat_origin.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition(beat_origin));
        }
        let is_playing = match p[9] {
            "1" => true,
            "0" => false,
            _ => {
                return Err(LinkSyncError::MalformedWireFrame(String::from(
                    "启停标记必须为 0 或 1",
                )));
            }
        };
        Ok(LinkWireMessage {
            version: LinkProtocolVersion::new(
                parse_field(vp[0], "主版本号无效")?,
                parse_field(vp[1], "次版本号无效")?,
            )?,
            kind: LinkWireKind::from_tag(p[2])?,
            sender: LinkNodeId::new(p[3])?,
            session_id: LinkSessionId::new(p[4])?,
            timestamp_us: parse_field(p[5], "时间戳字段无效")?,
            tempo_bpm,
            beat_origin,
            quantum,
            is_playing,
            revision: parse_field(p[10], "修订号字段无效")?,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkSyncSnapshot {
    pub snapshot_id: u64,
    pub tempo_bpm: f64,
    pub beat: f64,
    pub phase: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkTickReport {
    pub current_beat: f64,
    pub current_phase: f64,
    pub transport_state: TransportState,
    pub timed_out_peers: Vec<LinkNodeId>,
    pub heartbeat_due: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkSyncDiagnostics {
    pub session_id: LinkSessionId,
    pub enabled: bool,
    pub alive_peer_count: usize,
    pub median_rtt_us: u64,
    pub backward_jump_count: u64,
    pub quality_histogram: BTreeMap<String, usize>,
    pub event_count: usize,
    pub snapshot_count: usize,
}

pub struct LinkSyncEngine {
    node_id: LinkNodeId,
    session_id: LinkSessionId,
    enabled: bool,
    start_stop_sync_enabled: bool,
    quantum: Quantum,
    timeline: LinkTimeline,
    start_stop: LinkStartStopState,
    peers: LinkPeerRegistry,
    clock_guard: MonotonicClockGuard,
    compensator: LatencyCompensator,
    last_heartbeat_us: u64,
    event_count: usize,
    next_snapshot_id: u64,
    snapshots: BTreeMap<u64, LinkSyncSnapshot>,
}

impl LinkSyncEngine {
    pub fn new(
        node_id: LinkNodeId,
        session_id: LinkSessionId,
        display_name: impl Into<String>,
        initial_time_us: u64,
    ) -> LinkResult<Self> {
        let name = display_name.into();
        if name.is_empty() || name.len() > MAX_DISPLAY_NAME_LEN {
            return Err(LinkSyncError::InvalidDisplayName(name));
        }
        Ok(Self {
            timeline: LinkTimeline::new(TempoBpm::default_tempo(), 0.0, initial_time_us)?,
            start_stop: LinkStartStopState::new_stopped(node_id.clone(), initial_time_us),
            peers: LinkPeerRegistry::new(MAX_PEERS_DEFAULT)?,
            clock_guard: MonotonicClockGuard::new(
                ClockGuardPolicy::SmoothVirtualOffset,
                initial_time_us,
            ),
            compensator: LatencyCompensator::new(LatencyOffsetMicros::zero(), 48_000, 256, 1_500)?,
            node_id,
            session_id,
            enabled: false,
            start_stop_sync_enabled: true,
            quantum: Quantum::default_four_four(),
            last_heartbeat_us: initial_time_us,
            event_count: 0,
            next_snapshot_id: 1,
            snapshots: BTreeMap::new(),
        })
    }
    pub fn session_id(&self) -> &LinkSessionId {
        &self.session_id
    }
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
    pub fn timeline(&self) -> &LinkTimeline {
        &self.timeline
    }
    pub fn start_stop_state(&self) -> &LinkStartStopState {
        &self.start_stop
    }

    fn push_event(&mut self) {
        self.event_count = self.event_count.saturating_add(1);
    }
    fn merge_start_stop_if_enabled(&mut self, incoming: &LinkStartStopState) {
        if self.start_stop_sync_enabled {
            let (merged, changed) = self.start_stop.merge_with(incoming);
            if changed {
                self.start_stop = merged;
            }
        }
    }
    fn ensure_enabled(&self) -> LinkResult<()> {
        if self.enabled {
            Ok(())
        } else {
            Err(LinkSyncError::EngineDisabled)
        }
    }
    fn advance_clock(&mut self, raw_us: u64) -> LinkResult<u64> {
        let prev = self.clock_guard.backward_jump_count();
        let mono = self.clock_guard.advance(raw_us)?;
        if self.clock_guard.backward_jump_count() > prev {
            self.push_event();
        }
        Ok(mono)
    }

    pub fn enable(&mut self, raw_us: u64) -> LinkResult<()> {
        let now = self.advance_clock(raw_us)?;
        self.enabled = true;
        self.last_heartbeat_us = now;
        self.push_event();
        Ok(())
    }
    pub fn disable(&mut self, raw_us: u64) -> LinkResult<()> {
        let _ = self.advance_clock(raw_us)?;
        self.enabled = false;
        self.push_event();
        Ok(())
    }
    pub fn set_start_stop_sync_enabled(&mut self, enabled: bool) {
        self.start_stop_sync_enabled = enabled;
    }
    pub fn set_latency_offset(&mut self, offset: LatencyOffsetMicros) {
        self.compensator.set_output_offset(offset);
    }
    pub fn set_quantum(&mut self, q: Quantum) {
        self.quantum = q;
        self.push_event();
    }
    pub fn set_tempo(&mut self, bpm: TempoBpm, raw_us: u64) -> LinkResult<()> {
        self.ensure_enabled()?;
        let now = self.advance_clock(raw_us)?;
        self.timeline = self.timeline.rebase_at_time(bpm, now)?;
        self.push_event();
        Ok(())
    }
    pub fn request_beat_at_time(&mut self, desired: f64, raw_us: u64) -> LinkResult<()> {
        self.ensure_enabled()?;
        let now = self.advance_clock(raw_us)?;
        self.timeline = self
            .timeline
            .request_beat_at_time(desired, now, self.quantum)?;
        self.push_event();
        Ok(())
    }
    pub fn force_beat_at_time(&mut self, desired: f64, raw_us: u64) -> LinkResult<()> {
        self.ensure_enabled()?;
        let now = self.advance_clock(raw_us)?;
        self.timeline = self.timeline.force_beat_at_time(desired, now)?;
        self.push_event();
        Ok(())
    }
    pub fn request_play(&mut self, raw_us: u64, mode: QuantizeAlignmentMode) -> LinkResult<u64> {
        self.schedule_transport(true, raw_us, mode)
    }
    pub fn request_stop(&mut self, raw_us: u64, mode: QuantizeAlignmentMode) -> LinkResult<u64> {
        self.schedule_transport(false, raw_us, mode)
    }
    fn schedule_transport(
        &mut self,
        play: bool,
        raw_us: u64,
        mode: QuantizeAlignmentMode,
    ) -> LinkResult<u64> {
        self.ensure_enabled()?;
        if !self.start_stop_sync_enabled {
            return Err(LinkSyncError::StartStopSyncDisabled);
        }
        let now = self.advance_clock(raw_us)?;
        let at = self
            .timeline
            .resolve_alignment_time(now, self.quantum, mode)?;
        self.start_stop = self
            .start_stop
            .schedule_transition(play, at, self.node_id.clone());
        self.push_event();
        Ok(at)
    }

    pub fn ingest_peer_announce(
        &mut self,
        a: LinkPeerAnnounce,
        raw_us: u64,
    ) -> LinkResult<Option<SessionMergeReceipt>> {
        self.ensure_enabled()?;
        if !a
            .protocol_version
            .is_compatible_with(LinkProtocolVersion::current())
        {
            return Err(LinkSyncError::InvalidProtocolVersion {
                major: a.protocol_version.major(),
                minor: a.protocol_version.minor(),
            });
        }
        let now = self.advance_clock(raw_us)?;
        let is_new = self.peers.get_peer(&a.node_id).is_none();
        let (peer_sid, peer_tl, peer_ss) = (
            a.session_id.clone(),
            a.timeline.clone(),
            a.start_stop.clone(),
        );
        self.peers.upsert_announce(a, now)?;
        if is_new {
            self.push_event();
        }
        if peer_sid == self.session_id {
            self.merge_start_stop_if_enabled(&peer_ss);
            return Ok(None);
        }
        let local = LinkSessionSnapshot {
            session_id: self.session_id.clone(),
            peer_count: self.peers.peers_in_session(&self.session_id).len() + 1,
            timeline: self.timeline.clone(),
            start_stop: self.start_stop.clone(),
        };
        let remote = LinkSessionSnapshot {
            session_id: peer_sid.clone(),
            peer_count: self.peers.peers_in_session(&peer_sid).len(),
            timeline: peer_tl,
            start_stop: peer_ss.clone(),
        };
        let receipt = LinkSessionMerger::plan_merge(&local, &remote, &mut self.peers, now)?;
        self.session_id = receipt.winning_session.clone();
        self.timeline = receipt.adopted_timeline.clone();
        self.merge_start_stop_if_enabled(&peer_ss);
        self.push_event();
        Ok(Some(receipt))
    }

    pub fn ingest_start_stop_update(
        &mut self,
        incoming: LinkStartStopState,
        raw_us: u64,
    ) -> LinkResult<bool> {
        self.ensure_enabled()?;
        if !self.start_stop_sync_enabled {
            return Err(LinkSyncError::StartStopSyncDisabled);
        }
        let _ = self.advance_clock(raw_us)?;
        let (merged, updated) = self.start_stop.merge_with(&incoming);
        if updated {
            self.start_stop = merged;
            self.push_event();
        }
        Ok(updated)
    }

    pub fn tick(&mut self, raw_us: u64) -> LinkResult<LinkTickReport> {
        let now = self.advance_clock(raw_us)?;
        let timed_out_peers = self.peers.evict_stale_peers(now, DEFAULT_PEER_TIMEOUT_US);
        for _ in &timed_out_peers {
            self.push_event();
        }
        let heartbeat_due = self.enabled
            && now.saturating_sub(self.last_heartbeat_us) >= DEFAULT_HEARTBEAT_INTERVAL_US;
        if heartbeat_due {
            self.last_heartbeat_us = now;
        }
        let current_beat = self.timeline.beat_at_time(now)?;
        Ok(LinkTickReport {
            current_beat,
            current_phase: self.quantum.normalize_phase(current_beat)?.value(),
            transport_state: self.start_stop.effective_state_at(now),
            timed_out_peers,
            heartbeat_due,
        })
    }

    pub fn capture_audio_slice(
        &mut self,
        raw_cb_us: u64,
        frames: u32,
    ) -> LinkResult<AudioSliceSyncFrame> {
        self.ensure_enabled()?;
        let cb = self.advance_clock(raw_cb_us)?;
        let start_us = self.compensator.callback_to_audible_time_us(cb)?;
        let end_us = start_us
            .checked_add(self.compensator.frames_to_micros(frames))
            .ok_or(LinkSyncError::TimeOverflow)?;
        let start_beat = self.timeline.beat_at_time(start_us)?;
        Ok(AudioSliceSyncFrame {
            frame_count: frames,
            sample_rate_hz: self.compensator.sample_rate_hz(),
            start_beat,
            end_beat: self.timeline.beat_at_time(end_us)?,
            crossings: self.compensator.detect_quantum_crossings(
                &self.timeline,
                self.quantum,
                cb,
                frames,
            )?,
        })
    }

    pub fn build_alive_wire_message(&self, now_us: u64) -> LinkWireMessage {
        LinkWireMessage {
            version: LinkProtocolVersion::current(),
            kind: LinkWireKind::Alive,
            sender: self.node_id.clone(),
            session_id: self.session_id.clone(),
            timestamp_us: now_us,
            tempo_bpm: self.timeline.tempo().get(),
            beat_origin: self.timeline.beat_origin(),
            quantum: self.quantum.get(),
            is_playing: self.start_stop.is_playing(),
            revision: self.timeline.revision(),
        }
    }

    pub fn record_snapshot(&mut self, raw_us: u64) -> LinkResult<u64> {
        let now = self.advance_clock(raw_us)?;
        let beat = self.timeline.beat_at_time(now)?;
        let id = self.next_snapshot_id;
        let snap = LinkSyncSnapshot {
            snapshot_id: id,
            tempo_bpm: self.timeline.tempo().get(),
            beat,
            phase: self.quantum.normalize_phase(beat)?.value(),
        };
        if self.snapshots.len() >= MAX_SNAPSHOTS_DEFAULT
            && let Some(oldest) = self.snapshots.keys().next().copied()
        {
            self.snapshots.remove(&oldest);
        }
        self.snapshots.insert(id, snap);
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        Ok(id)
    }

    pub fn diagnostics(&self) -> LinkSyncDiagnostics {
        LinkSyncDiagnostics {
            session_id: self.session_id.clone(),
            enabled: self.enabled,
            alive_peer_count: self.peers.alive_count(),
            median_rtt_us: self.peers.median_rtt_us(),
            backward_jump_count: self.clock_guard.backward_jump_count(),
            quality_histogram: self.peers.clock_quality_histogram(),
            event_count: self.event_count,
            snapshot_count: self.snapshots.len(),
        }
    }
}

#[cfg(test)]
mod tests;
