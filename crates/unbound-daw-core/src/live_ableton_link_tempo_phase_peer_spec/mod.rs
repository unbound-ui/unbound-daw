use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;
const DEFAULT_BPM: f64 = 120.0;
const MIN_QUANTUM: f64 = 1.0;
const MAX_QUANTUM: f64 = 64.0;
const DEFAULT_QUANTUM: f64 = 4.0;
const DEFAULT_MAX_PHASE_JUMP_BEATS: f64 = 2.0;
const DEFAULT_PEER_TTL_US: u64 = 5_000_000;
const DEFAULT_RTT_WINDOW_SIZE: usize = 11;
const DEFAULT_MAX_RTT_US: i64 = 250_000;
const MICROSECONDS_PER_MINUTE: f64 = 60_000_000.0;
const EPSILON: f64 = 1e-9;
const MAX_EVENT_LOG_LEN: usize = 128;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PeerId(pub String);

impl PeerId {
    pub fn new(value: impl Into<String>) -> Result<Self, LinkSyncError> {
        let raw = value.into();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(LinkSyncError::InvalidPeerId("节点标识不能为空".to_string()));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for PeerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionId(pub String);

impl SessionId {
    pub fn new(value: impl Into<String>) -> Result<Self, LinkSyncError> {
        let raw = value.into();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(LinkSyncError::InvalidSessionId(
                "会话标识不能为空".to_string(),
            ));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LamportVersion {
    pub lamport: u64,
    pub origin: PeerId,
}

impl LamportVersion {
    pub fn new(lamport: u64, origin: PeerId) -> Self {
        Self { lamport, origin }
    }

    pub fn next(&self, origin: PeerId) -> Self {
        Self {
            lamport: self.lamport.saturating_add(1),
            origin,
        }
    }

    pub fn merge_next(&self, other: &Self, origin: PeerId) -> Self {
        let max_tick = self.lamport.max(other.lamport);
        Self {
            lamport: max_tick.saturating_add(1),
            origin,
        }
    }
}

impl Ord for LamportVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        self.lamport
            .cmp(&other.lamport)
            .then_with(|| self.origin.cmp(&other.origin))
    }
}

impl PartialOrd for LamportVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimelineState {
    pub bpm: f64,
    pub beat_origin: f64,
    pub time_origin_us: i64,
    pub quantum: f64,
    pub is_playing: bool,
    pub timeline_version: LamportVersion,
    pub start_stop_version: LamportVersion,
}

impl TimelineState {
    pub fn initial(origin: PeerId, time_origin_us: i64) -> Self {
        let version = LamportVersion::new(1, origin);
        Self {
            bpm: DEFAULT_BPM,
            beat_origin: 0.0,
            time_origin_us,
            quantum: DEFAULT_QUANTUM,
            is_playing: false,
            timeline_version: version.clone(),
            start_stop_version: version,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PeerRecord {
    pub peer_id: PeerId,
    pub session_id: SessionId,
    pub display_name: String,
    pub last_seen_us: i64,
    pub timeline: TimelineState,
    pub is_local: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PeerAnnouncement {
    pub peer_id: PeerId,
    pub session_id: SessionId,
    pub display_name: String,
    pub announced_at_us: i64,
    pub timeline: TimelineState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockSample {
    pub local_send_us: i64,
    pub remote_recv_us: i64,
    pub remote_send_us: i64,
    pub local_recv_us: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockFilterStats {
    pub sample_count: usize,
    pub accepted_count: usize,
    pub rejected_count: usize,
    pub median_offset_us: i64,
    pub median_rtt_us: i64,
    pub min_rtt_us: Option<i64>,
    pub max_rtt_us: Option<i64>,
    pub jitter_us: i64,
}

#[derive(Clone, Debug)]
pub struct RttClockFilter {
    window_size: usize,
    max_rtt_us: i64,
    offsets_us: Vec<i64>,
    rtts_us: Vec<i64>,
    accepted_count: usize,
    rejected_count: usize,
}

impl RttClockFilter {
    pub fn new(window_size: usize, max_rtt_us: i64) -> Result<Self, LinkSyncError> {
        if window_size == 0 {
            return Err(LinkSyncError::InvalidConfig(
                "往返时延窗口大小必须大于零".to_string(),
            ));
        }
        if max_rtt_us <= 0 {
            return Err(LinkSyncError::InvalidConfig(
                "最大往返时延阈值必须大于零".to_string(),
            ));
        }
        Ok(Self {
            window_size,
            max_rtt_us,
            offsets_us: Vec::new(),
            rtts_us: Vec::new(),
            accepted_count: 0,
            rejected_count: 0,
        })
    }

    pub fn push_sample(&mut self, sample: ClockSample) -> Result<(i64, i64), LinkSyncError> {
        if sample.local_recv_us < sample.local_send_us {
            self.rejected_count = self.rejected_count.saturating_add(1);
            return Err(LinkSyncError::InvalidClockSample(
                "本地接收时间戳早于本地发送时间戳".to_string(),
            ));
        }
        if sample.remote_send_us < sample.remote_recv_us {
            self.rejected_count = self.rejected_count.saturating_add(1);
            return Err(LinkSyncError::InvalidClockSample(
                "远端发送时间戳早于远端接收时间戳".to_string(),
            ));
        }
        let local_span = sample
            .local_recv_us
            .checked_sub(sample.local_send_us)
            .ok_or_else(|| LinkSyncError::InvalidClockSample("本地时间跨度溢出".to_string()))?;
        let remote_span = sample
            .remote_send_us
            .checked_sub(sample.remote_recv_us)
            .ok_or_else(|| LinkSyncError::InvalidClockSample("远端时间跨度溢出".to_string()))?;
        let rtt_us = local_span
            .checked_sub(remote_span)
            .ok_or_else(|| LinkSyncError::InvalidClockSample("往返时延计算溢出".to_string()))?;
        if rtt_us < 0 || rtt_us > self.max_rtt_us {
            self.rejected_count = self.rejected_count.saturating_add(1);
            return Err(LinkSyncError::InvalidClockSample(format!(
                "往返时延 {rtt_us} 微秒超出允许范围 [0, {}]",
                self.max_rtt_us
            )));
        }
        let diff_in = i128::from(sample.remote_recv_us) - i128::from(sample.local_send_us);
        let diff_out = i128::from(sample.remote_send_us) - i128::from(sample.local_recv_us);
        let offset_i128 = (diff_in + diff_out) / 2;
        let offset_us = i64::try_from(offset_i128)
            .map_err(|_| LinkSyncError::InvalidClockSample("时钟偏移值超出范围".to_string()))?;
        if self.offsets_us.len() == self.window_size {
            self.offsets_us.remove(0);
            self.rtts_us.remove(0);
        }
        self.offsets_us.push(offset_us);
        self.rtts_us.push(rtt_us);
        self.accepted_count = self.accepted_count.saturating_add(1);
        Ok((offset_us, rtt_us))
    }

    pub fn median_offset_us(&self) -> i64 {
        compute_median(&self.offsets_us)
    }

    pub fn median_rtt_us(&self) -> i64 {
        compute_median(&self.rtts_us)
    }

    pub fn stats(&self) -> ClockFilterStats {
        let min_rtt_us = self.rtts_us.iter().copied().min();
        let max_rtt_us = self.rtts_us.iter().copied().max();
        let jitter_us = match (min_rtt_us, max_rtt_us) {
            (Some(lo), Some(hi)) => hi.saturating_sub(lo),
            _ => 0,
        };
        ClockFilterStats {
            sample_count: self.offsets_us.len(),
            accepted_count: self.accepted_count,
            rejected_count: self.rejected_count,
            median_offset_us: self.median_offset_us(),
            median_rtt_us: self.median_rtt_us(),
            min_rtt_us,
            max_rtt_us,
            jitter_us,
        }
    }

    pub fn reset(&mut self) {
        self.offsets_us.clear();
        self.rtts_us.clear();
        self.accepted_count = 0;
        self.rejected_count = 0;
    }
}

fn compute_median(values: &[i64]) -> i64 {
    if values.is_empty() {
        return 0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        let sum = i128::from(sorted[mid - 1]) + i128::from(sorted[mid]);
        (sum / 2) as i64
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkSyncConfig {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub min_quantum: f64,
    pub max_quantum: f64,
    pub max_phase_jump_beats: f64,
    pub peer_ttl_us: u64,
    pub rtt_window_size: usize,
    pub max_rtt_us: i64,
    pub start_stop_sync_enabled: bool,
}

impl LinkSyncConfig {
    pub fn default_config() -> Self {
        Self {
            min_bpm: MIN_BPM,
            max_bpm: MAX_BPM,
            min_quantum: MIN_QUANTUM,
            max_quantum: MAX_QUANTUM,
            max_phase_jump_beats: DEFAULT_MAX_PHASE_JUMP_BEATS,
            peer_ttl_us: DEFAULT_PEER_TTL_US,
            rtt_window_size: DEFAULT_RTT_WINDOW_SIZE,
            max_rtt_us: DEFAULT_MAX_RTT_US,
            start_stop_sync_enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), LinkSyncError> {
        if !self.min_bpm.is_finite() || !self.max_bpm.is_finite() {
            return Err(LinkSyncError::InvalidConfig(
                "速度上下限必须为有限数值".to_string(),
            ));
        }
        if self.min_bpm <= 0.0 || self.max_bpm < self.min_bpm {
            return Err(LinkSyncError::InvalidConfig(
                "速度上下限区间无效".to_string(),
            ));
        }
        if !self.min_quantum.is_finite() || !self.max_quantum.is_finite() {
            return Err(LinkSyncError::InvalidConfig(
                "拍号周期上下限必须为有限数值".to_string(),
            ));
        }
        if self.min_quantum < 1.0 || self.max_quantum < self.min_quantum {
            return Err(LinkSyncError::InvalidConfig(
                "拍号周期上下限区间无效".to_string(),
            ));
        }
        if !self.max_phase_jump_beats.is_finite() || self.max_phase_jump_beats <= 0.0 {
            return Err(LinkSyncError::InvalidConfig(
                "相位跳变上限必须为正有限数值".to_string(),
            ));
        }
        if self.peer_ttl_us == 0 {
            return Err(LinkSyncError::InvalidConfig(
                "节点生存时间阈值必须大于零".to_string(),
            ));
        }
        if self.rtt_window_size == 0 {
            return Err(LinkSyncError::InvalidConfig(
                "往返时延窗口大小必须大于零".to_string(),
            ));
        }
        if self.max_rtt_us <= 0 {
            return Err(LinkSyncError::InvalidConfig(
                "最大往返时延阈值必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkSyncError {
    InvalidConfig(String),
    InvalidPeerId(String),
    InvalidSessionId(String),
    InvalidBpm(String),
    InvalidQuantum(String),
    InvalidTimestamp(String),
    ClockRegression { previous_us: i64, current_us: i64 },
    InvalidClockSample(String),
    PeerNotFound(String),
    SessionMismatch { expected: String, actual: String },
}

impl fmt::Display for LinkSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "配置参数无效: {msg}"),
            Self::InvalidPeerId(msg) => write!(f, "节点标识无效: {msg}"),
            Self::InvalidSessionId(msg) => write!(f, "会话标识无效: {msg}"),
            Self::InvalidBpm(msg) => write!(f, "速度值无效: {msg}"),
            Self::InvalidQuantum(msg) => write!(f, "拍号周期无效: {msg}"),
            Self::InvalidTimestamp(msg) => write!(f, "时间戳无效: {msg}"),
            Self::ClockRegression {
                previous_us,
                current_us,
            } => write!(
                f,
                "检测到时钟回退: 上次 {previous_us} 微秒，当前 {current_us} 微秒"
            ),
            Self::InvalidClockSample(msg) => write!(f, "时钟采样无效: {msg}"),
            Self::PeerNotFound(peer) => write!(f, "未找到目标节点: {peer}"),
            Self::SessionMismatch { expected, actual } => {
                write!(f, "会话标识不匹配: 期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl Error for LinkSyncError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictResolution {
    AdoptedRemote,
    KeptLocal,
    SessionJoined,
    StartStopAdopted,
    StartStopIgnored,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SyncEvent {
    PeerJoined {
        peer_id: PeerId,
        session_id: SessionId,
        at_us: i64,
    },
    PeerLeft {
        peer_id: PeerId,
        at_us: i64,
    },
    GhostPeerPruned {
        peer_id: PeerId,
        last_seen_us: i64,
        pruned_at_us: i64,
    },
    TimelineUpdated {
        source: PeerId,
        bpm: f64,
        version: LamportVersion,
        resolution: ConflictResolution,
    },
    TransportChanged {
        source: PeerId,
        is_playing: bool,
        aligned_beat: f64,
        version: LamportVersion,
    },
    BpmClamped {
        requested: f64,
        clamped: f64,
    },
    PhaseClamped {
        requested_delta: f64,
        clamped_delta: f64,
    },
    ClockRegressionBlocked {
        previous_us: i64,
        current_us: i64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkStateSnapshot {
    pub session_id: SessionId,
    pub local_peer_id: PeerId,
    pub snapshot_time_us: i64,
    pub bpm: f64,
    pub quantum: f64,
    pub beat: f64,
    pub phase: f64,
    pub is_playing: bool,
    pub timeline_version: LamportVersion,
    pub start_stop_version: LamportVersion,
    pub peer_count: usize,
    pub peers: BTreeMap<PeerId, PeerRecord>,
    pub clock_stats: ClockFilterStats,
    pub checksum: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkDiagnosticReport {
    pub summary: String,
    pub active_peers: usize,
    pub pruned_ghost_count: u64,
    pub conflict_count: u64,
    pub clamped_event_count: u64,
    pub clock_regression_count: u64,
    pub median_offset_us: i64,
    pub median_rtt_us: i64,
    pub is_synced: bool,
    pub warnings: Vec<String>,
    pub recent_events: Vec<SyncEvent>,
}

pub fn clamp_bpm(bpm: f64, min_bpm: f64, max_bpm: f64) -> Result<(f64, bool), LinkSyncError> {
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(LinkSyncError::InvalidBpm(
            "速度值必须为正有限数值".to_string(),
        ));
    }
    if !min_bpm.is_finite() || !max_bpm.is_finite() || max_bpm < min_bpm {
        return Err(LinkSyncError::InvalidConfig("速度钳位区间无效".to_string()));
    }
    let clamped = bpm.clamp(min_bpm, max_bpm);
    let was_clamped = (clamped - bpm).abs() > EPSILON;
    Ok((clamped, was_clamped))
}

pub fn clamp_quantum(
    quantum: f64,
    min_quantum: f64,
    max_quantum: f64,
) -> Result<(f64, bool), LinkSyncError> {
    if !quantum.is_finite() || quantum <= 0.0 {
        return Err(LinkSyncError::InvalidQuantum(
            "拍号周期必须为正有限数值".to_string(),
        ));
    }
    if !min_quantum.is_finite() || !max_quantum.is_finite() || max_quantum < min_quantum {
        return Err(LinkSyncError::InvalidConfig(
            "拍号周期钳位区间无效".to_string(),
        ));
    }
    let clamped = quantum.clamp(min_quantum, max_quantum);
    let was_clamped = (clamped - quantum).abs() > EPSILON;
    Ok((clamped, was_clamped))
}

pub fn clamp_phase_delta(delta: f64, max_jump: f64) -> Result<(f64, bool), LinkSyncError> {
    if !delta.is_finite() {
        return Err(LinkSyncError::InvalidBpm(
            "相位偏移量必须为有限数值".to_string(),
        ));
    }
    if !max_jump.is_finite() || max_jump <= 0.0 {
        return Err(LinkSyncError::InvalidConfig(
            "相位跳变上限必须为正有限数值".to_string(),
        ));
    }
    let clamped = delta.clamp(-max_jump, max_jump);
    let was_clamped = (clamped - delta).abs() > EPSILON;
    Ok((clamped, was_clamped))
}

pub fn beat_for_time(timeline: &TimelineState, time_us: i64) -> Result<f64, LinkSyncError> {
    if !timeline.bpm.is_finite() || timeline.bpm <= 0.0 {
        return Err(LinkSyncError::InvalidBpm(
            "时间线速度值必须为正有限数值".to_string(),
        ));
    }
    let delta_us = (i128::from(time_us) - i128::from(timeline.time_origin_us)) as f64;
    let delta_beats = delta_us * timeline.bpm / MICROSECONDS_PER_MINUTE;
    let beat = timeline.beat_origin + delta_beats;
    if !beat.is_finite() {
        return Err(LinkSyncError::InvalidTimestamp(
            "拍点计算结果超出有限范围".to_string(),
        ));
    }
    Ok(beat)
}

pub fn time_for_beat(timeline: &TimelineState, beat: f64) -> Result<i64, LinkSyncError> {
    if !timeline.bpm.is_finite() || timeline.bpm <= 0.0 {
        return Err(LinkSyncError::InvalidBpm(
            "时间线速度值必须为正有限数值".to_string(),
        ));
    }
    if !beat.is_finite() {
        return Err(LinkSyncError::InvalidTimestamp(
            "目标拍点必须为有限数值".to_string(),
        ));
    }
    let delta_beats = beat - timeline.beat_origin;
    let delta_us = (delta_beats * MICROSECONDS_PER_MINUTE / timeline.bpm).round();
    if !delta_us.is_finite() {
        return Err(LinkSyncError::InvalidTimestamp(
            "时间计算结果超出有限范围".to_string(),
        ));
    }
    let result = i128::from(timeline.time_origin_us) + delta_us as i128;
    i64::try_from(result)
        .map_err(|_| LinkSyncError::InvalidTimestamp("时间戳超出 64 位整数范围".to_string()))
}

pub fn phase_for_beat(beat: f64, quantum: f64) -> Result<f64, LinkSyncError> {
    if !beat.is_finite() {
        return Err(LinkSyncError::InvalidTimestamp(
            "拍点必须为有限数值".to_string(),
        ));
    }
    if !quantum.is_finite() || quantum <= 0.0 {
        return Err(LinkSyncError::InvalidQuantum(
            "拍号周期必须为正有限数值".to_string(),
        ));
    }
    let rem = beat.rem_euclid(quantum);
    if (rem - quantum).abs() < EPSILON {
        Ok(0.0)
    } else {
        Ok(rem)
    }
}

pub fn next_quantum_boundary(beat: f64, quantum: f64) -> Result<f64, LinkSyncError> {
    let phase = phase_for_beat(beat, quantum)?;
    if phase <= EPSILON {
        Ok(beat)
    } else {
        Ok(beat + (quantum - phase))
    }
}

pub fn resolve_version_conflict(
    local: &LamportVersion,
    remote: &LamportVersion,
) -> ConflictResolution {
    match remote.cmp(local) {
        Ordering::Greater => ConflictResolution::AdoptedRemote,
        Ordering::Less | Ordering::Equal => ConflictResolution::KeptLocal,
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(1_099_511_628_211);
    }
}

pub fn compute_snapshot_checksum(snapshot: &LinkStateSnapshot) -> u64 {
    let mut hash: u64 = 14_695_981_039_346_656_037;
    fnv1a_update(&mut hash, snapshot.session_id.as_str().as_bytes());
    fnv1a_update(&mut hash, snapshot.local_peer_id.as_str().as_bytes());
    fnv1a_update(&mut hash, &snapshot.snapshot_time_us.to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.bpm.to_bits().to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.quantum.to_bits().to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.beat.to_bits().to_le_bytes());
    fnv1a_update(&mut hash, &snapshot.phase.to_bits().to_le_bytes());
    fnv1a_update(&mut hash, &[u8::from(snapshot.is_playing)]);
    fnv1a_update(&mut hash, &snapshot.timeline_version.lamport.to_le_bytes());
    fnv1a_update(
        &mut hash,
        snapshot.timeline_version.origin.as_str().as_bytes(),
    );
    fnv1a_update(
        &mut hash,
        &snapshot.start_stop_version.lamport.to_le_bytes(),
    );
    fnv1a_update(
        &mut hash,
        snapshot.start_stop_version.origin.as_str().as_bytes(),
    );
    for (peer_id, rec) in &snapshot.peers {
        fnv1a_update(&mut hash, peer_id.as_str().as_bytes());
        fnv1a_update(&mut hash, rec.session_id.as_str().as_bytes());
        fnv1a_update(&mut hash, &rec.last_seen_us.to_le_bytes());
        fnv1a_update(&mut hash, &rec.timeline.bpm.to_bits().to_le_bytes());
        fnv1a_update(&mut hash, &[u8::from(rec.timeline.is_playing)]);
    }
    hash
}

#[derive(Clone, Debug)]
pub struct LinkSessionNode {
    local_peer_id: PeerId,
    session_id: SessionId,
    config: LinkSyncConfig,
    timeline: TimelineState,
    peers: BTreeMap<PeerId, PeerRecord>,
    clock_filter: RttClockFilter,
    last_now_us: i64,
    pruned_ghost_count: u64,
    conflict_count: u64,
    clamped_event_count: u64,
    clock_regression_count: u64,
    events: Vec<SyncEvent>,
}

impl LinkSessionNode {
    pub fn new(
        local_peer_id: PeerId,
        session_id: SessionId,
        display_name: String,
        initial_time_us: i64,
        config: LinkSyncConfig,
    ) -> Result<Self, LinkSyncError> {
        config.validate()?;
        let clock_filter = RttClockFilter::new(config.rtt_window_size, config.max_rtt_us)?;
        let timeline = TimelineState::initial(local_peer_id.clone(), initial_time_us);
        let mut peers = BTreeMap::new();
        let local_record = PeerRecord {
            peer_id: local_peer_id.clone(),
            session_id: session_id.clone(),
            display_name,
            last_seen_us: initial_time_us,
            timeline: timeline.clone(),
            is_local: true,
        };
        peers.insert(local_peer_id.clone(), local_record);
        Ok(Self {
            local_peer_id,
            session_id,
            config,
            timeline,
            peers,
            clock_filter,
            last_now_us: initial_time_us,
            pruned_ghost_count: 0,
            conflict_count: 0,
            clamped_event_count: 0,
            clock_regression_count: 0,
            events: Vec::new(),
        })
    }

    pub fn local_peer_id(&self) -> &PeerId {
        &self.local_peer_id
    }

    pub fn session_id(&self) -> &SessionId {
        &self.session_id
    }

    pub fn config(&self) -> &LinkSyncConfig {
        &self.config
    }

    pub fn timeline(&self) -> &TimelineState {
        &self.timeline
    }

    pub fn peer_count(&self) -> usize {
        self.peers.len()
    }

    pub fn active_peer_ids(&self) -> BTreeSet<PeerId> {
        self.peers.keys().cloned().collect()
    }

    pub fn beat_at_time(&self, time_us: i64) -> Result<f64, LinkSyncError> {
        beat_for_time(&self.timeline, time_us)
    }

    pub fn time_at_beat(&self, beat: f64) -> Result<i64, LinkSyncError> {
        time_for_beat(&self.timeline, beat)
    }

    pub fn phase_at_time(&self, time_us: i64, quantum: f64) -> Result<f64, LinkSyncError> {
        let beat = beat_for_time(&self.timeline, time_us)?;
        phase_for_beat(beat, quantum)
    }

    pub fn next_quantum_beat(&self, from_beat: f64, quantum: f64) -> Result<f64, LinkSyncError> {
        next_quantum_boundary(from_beat, quantum)
    }

    fn advance_clock(&mut self, now_us: i64) -> Result<(), LinkSyncError> {
        if now_us < self.last_now_us {
            let previous_us = self.last_now_us;
            self.clock_regression_count = self.clock_regression_count.saturating_add(1);
            self.push_event(SyncEvent::ClockRegressionBlocked {
                previous_us,
                current_us: now_us,
            });
            return Err(LinkSyncError::ClockRegression {
                previous_us,
                current_us: now_us,
            });
        }
        self.last_now_us = now_us;
        if let Some(local) = self.peers.get_mut(&self.local_peer_id) {
            local.last_seen_us = now_us;
        }
        Ok(())
    }

    fn sync_local_record(&mut self, now_us: i64) {
        if let Some(local) = self.peers.get_mut(&self.local_peer_id) {
            local.last_seen_us = now_us;
            local.timeline = self.timeline.clone();
        }
    }

    fn push_event(&mut self, event: SyncEvent) {
        if self.events.len() == MAX_EVENT_LOG_LEN {
            self.events.remove(0);
        }
        self.events.push(event);
    }

    pub fn set_tempo(&mut self, requested_bpm: f64, now_us: i64) -> Result<f64, LinkSyncError> {
        self.advance_clock(now_us)?;
        let (clamped, was_clamped) =
            clamp_bpm(requested_bpm, self.config.min_bpm, self.config.max_bpm)?;
        if was_clamped {
            self.clamped_event_count = self.clamped_event_count.saturating_add(1);
            self.push_event(SyncEvent::BpmClamped {
                requested: requested_bpm,
                clamped,
            });
        }
        let current_beat = beat_for_time(&self.timeline, now_us)?;
        let next_version = self
            .timeline
            .timeline_version
            .next(self.local_peer_id.clone());
        self.timeline.bpm = clamped;
        self.timeline.beat_origin = current_beat;
        self.timeline.time_origin_us = now_us;
        self.timeline.timeline_version = next_version.clone();
        self.sync_local_record(now_us);
        self.push_event(SyncEvent::TimelineUpdated {
            source: self.local_peer_id.clone(),
            bpm: clamped,
            version: next_version,
            resolution: ConflictResolution::KeptLocal,
        });
        Ok(clamped)
    }

    pub fn set_quantum(&mut self, quantum: f64, now_us: i64) -> Result<f64, LinkSyncError> {
        self.advance_clock(now_us)?;
        let (clamped, was_clamped) =
            clamp_quantum(quantum, self.config.min_quantum, self.config.max_quantum)?;
        if was_clamped {
            self.clamped_event_count = self.clamped_event_count.saturating_add(1);
        }
        self.timeline.quantum = clamped;
        self.timeline.timeline_version = self
            .timeline
            .timeline_version
            .next(self.local_peer_id.clone());
        self.sync_local_record(now_us);
        Ok(clamped)
    }

    pub fn request_beat_at_time(
        &mut self,
        requested_beat: f64,
        time_us: i64,
        quantum: f64,
    ) -> Result<f64, LinkSyncError> {
        self.advance_clock(time_us)?;
        let (clamped_quantum, _) =
            clamp_quantum(quantum, self.config.min_quantum, self.config.max_quantum)?;
        let current_beat = beat_for_time(&self.timeline, time_us)?;
        let current_phase = phase_for_beat(current_beat, clamped_quantum)?;
        let target_phase = phase_for_beat(requested_beat, clamped_quantum)?;
        let mut raw_delta = target_phase - current_phase;
        if raw_delta > clamped_quantum / 2.0 {
            raw_delta -= clamped_quantum;
        } else if raw_delta < -clamped_quantum / 2.0 {
            raw_delta += clamped_quantum;
        }
        let (clamped_delta, was_clamped) =
            clamp_phase_delta(raw_delta, self.config.max_phase_jump_beats)?;
        if was_clamped {
            self.clamped_event_count = self.clamped_event_count.saturating_add(1);
            self.push_event(SyncEvent::PhaseClamped {
                requested_delta: raw_delta,
                clamped_delta,
            });
        }
        let aligned_beat = current_beat + clamped_delta;
        self.timeline.beat_origin = aligned_beat;
        self.timeline.time_origin_us = time_us;
        self.timeline.quantum = clamped_quantum;
        self.timeline.timeline_version = self
            .timeline
            .timeline_version
            .next(self.local_peer_id.clone());
        self.sync_local_record(time_us);
        Ok(aligned_beat)
    }

    pub fn set_is_playing(&mut self, is_playing: bool, now_us: i64) -> Result<f64, LinkSyncError> {
        self.advance_clock(now_us)?;
        let current_beat = beat_for_time(&self.timeline, now_us)?;
        let aligned_beat = if is_playing {
            next_quantum_boundary(current_beat, self.timeline.quantum)?
        } else {
            current_beat
        };
        let next_ver = self
            .timeline
            .start_stop_version
            .next(self.local_peer_id.clone());
        self.timeline.is_playing = is_playing;
        self.timeline.start_stop_version = next_ver.clone();
        self.sync_local_record(now_us);
        self.push_event(SyncEvent::TransportChanged {
            source: self.local_peer_id.clone(),
            is_playing,
            aligned_beat,
            version: next_ver,
        });
        Ok(aligned_beat)
    }

    pub fn receive_announcement(
        &mut self,
        announcement: PeerAnnouncement,
        now_us: i64,
    ) -> Result<ConflictResolution, LinkSyncError> {
        if announcement.session_id != self.session_id {
            return Err(LinkSyncError::SessionMismatch {
                expected: self.session_id.to_string(),
                actual: announcement.session_id.to_string(),
            });
        }
        self.advance_clock(now_us)?;
        let (safe_bpm, bpm_clamped) = clamp_bpm(
            announcement.timeline.bpm,
            self.config.min_bpm,
            self.config.max_bpm,
        )?;
        if bpm_clamped {
            self.clamped_event_count = self.clamped_event_count.saturating_add(1);
            self.push_event(SyncEvent::BpmClamped {
                requested: announcement.timeline.bpm,
                clamped: safe_bpm,
            });
        }
        let (safe_quantum, _) = clamp_quantum(
            announcement.timeline.quantum,
            self.config.min_quantum,
            self.config.max_quantum,
        )?;
        let mut sanitized = announcement.timeline;
        sanitized.bpm = safe_bpm;
        sanitized.quantum = safe_quantum;

        let is_new_peer = !self.peers.contains_key(&announcement.peer_id);
        let record = PeerRecord {
            peer_id: announcement.peer_id.clone(),
            session_id: announcement.session_id.clone(),
            display_name: announcement.display_name,
            last_seen_us: now_us.max(announcement.announced_at_us),
            timeline: sanitized.clone(),
            is_local: announcement.peer_id == self.local_peer_id,
        };
        self.peers.insert(announcement.peer_id.clone(), record);
        if is_new_peer {
            self.push_event(SyncEvent::PeerJoined {
                peer_id: announcement.peer_id.clone(),
                session_id: announcement.session_id,
                at_us: now_us,
            });
        }

        let mut resolution =
            resolve_version_conflict(&self.timeline.timeline_version, &sanitized.timeline_version);
        if resolution == ConflictResolution::AdoptedRemote {
            self.conflict_count = self.conflict_count.saturating_add(1);
            self.timeline.bpm = sanitized.bpm;
            self.timeline.beat_origin = sanitized.beat_origin;
            self.timeline.time_origin_us = sanitized.time_origin_us;
            self.timeline.quantum = sanitized.quantum;
            self.timeline.timeline_version = sanitized.timeline_version.clone();
            self.push_event(SyncEvent::TimelineUpdated {
                source: announcement.peer_id.clone(),
                bpm: sanitized.bpm,
                version: sanitized.timeline_version.clone(),
                resolution,
            });
        } else if is_new_peer {
            resolution = ConflictResolution::SessionJoined;
        }

        if self.config.start_stop_sync_enabled {
            let ss_res = resolve_version_conflict(
                &self.timeline.start_stop_version,
                &sanitized.start_stop_version,
            );
            if ss_res == ConflictResolution::AdoptedRemote {
                let current_beat = beat_for_time(&self.timeline, now_us)?;
                let aligned = if sanitized.is_playing {
                    next_quantum_boundary(current_beat, self.timeline.quantum)?
                } else {
                    current_beat
                };
                self.timeline.is_playing = sanitized.is_playing;
                self.timeline.start_stop_version = sanitized.start_stop_version.clone();
                self.push_event(SyncEvent::TransportChanged {
                    source: announcement.peer_id,
                    is_playing: sanitized.is_playing,
                    aligned_beat: aligned,
                    version: sanitized.start_stop_version,
                });
                if matches!(
                    resolution,
                    ConflictResolution::KeptLocal | ConflictResolution::SessionJoined
                ) {
                    resolution = ConflictResolution::StartStopAdopted;
                }
            } else if sanitized.is_playing != self.timeline.is_playing
                && resolution == ConflictResolution::KeptLocal
            {
                resolution = ConflictResolution::StartStopIgnored;
            }
        }

        self.sync_local_record(now_us);
        Ok(resolution)
    }

    pub fn peer_leave(&mut self, peer_id: &PeerId, now_us: i64) -> Result<(), LinkSyncError> {
        self.advance_clock(now_us)?;
        if peer_id == &self.local_peer_id {
            return Err(LinkSyncError::InvalidPeerId(
                "不能从会话中移除本地节点".to_string(),
            ));
        }
        if self.peers.remove(peer_id).is_none() {
            return Err(LinkSyncError::PeerNotFound(peer_id.to_string()));
        }
        self.push_event(SyncEvent::PeerLeft {
            peer_id: peer_id.clone(),
            at_us: now_us,
        });
        Ok(())
    }

    pub fn prune_ghost_peers(&mut self, now_us: i64) -> Result<Vec<PeerId>, LinkSyncError> {
        self.advance_clock(now_us)?;
        let ttl = i128::from(self.config.peer_ttl_us);
        let mut expired = Vec::new();
        for (peer_id, record) in &self.peers {
            if record.is_local {
                continue;
            }
            let age = i128::from(now_us) - i128::from(record.last_seen_us);
            if age > ttl {
                expired.push((peer_id.clone(), record.last_seen_us));
            }
        }
        let mut pruned_ids = Vec::with_capacity(expired.len());
        for (peer_id, last_seen_us) in expired {
            self.peers.remove(&peer_id);
            self.pruned_ghost_count = self.pruned_ghost_count.saturating_add(1);
            self.push_event(SyncEvent::GhostPeerPruned {
                peer_id: peer_id.clone(),
                last_seen_us,
                pruned_at_us: now_us,
            });
            pruned_ids.push(peer_id);
        }
        Ok(pruned_ids)
    }

    pub fn record_clock_sample(
        &mut self,
        sample: ClockSample,
    ) -> Result<(i64, i64), LinkSyncError> {
        self.clock_filter.push_sample(sample)
    }

    pub fn local_to_session_time_us(&self, local_time_us: i64) -> i64 {
        local_time_us.saturating_add(self.clock_filter.median_offset_us())
    }

    pub fn snapshot(&self, now_us: i64) -> Result<LinkStateSnapshot, LinkSyncError> {
        if now_us < self.last_now_us {
            return Err(LinkSyncError::ClockRegression {
                previous_us: self.last_now_us,
                current_us: now_us,
            });
        }
        let beat = beat_for_time(&self.timeline, now_us)?;
        let phase = phase_for_beat(beat, self.timeline.quantum)?;
        let mut snapshot = LinkStateSnapshot {
            session_id: self.session_id.clone(),
            local_peer_id: self.local_peer_id.clone(),
            snapshot_time_us: now_us,
            bpm: self.timeline.bpm,
            quantum: self.timeline.quantum,
            beat,
            phase,
            is_playing: self.timeline.is_playing,
            timeline_version: self.timeline.timeline_version.clone(),
            start_stop_version: self.timeline.start_stop_version.clone(),
            peer_count: self.peers.len(),
            peers: self.peers.clone(),
            clock_stats: self.clock_filter.stats(),
            checksum: 0,
        };
        snapshot.checksum = compute_snapshot_checksum(&snapshot);
        Ok(snapshot)
    }

    pub fn diagnostic_report(&self, now_us: i64) -> Result<LinkDiagnosticReport, LinkSyncError> {
        if now_us < self.last_now_us {
            return Err(LinkSyncError::ClockRegression {
                previous_us: self.last_now_us,
                current_us: now_us,
            });
        }
        let stats = self.clock_filter.stats();
        let active_peers = self.peers.len();
        let mut warnings = Vec::new();
        if active_peers <= 1 {
            warnings.push("当前会话仅包含本地节点，尚未发现其他协同节点".to_string());
        }
        if stats.sample_count == 0 && active_peers > 1 {
            warnings.push("尚未采集到有效的往返时延时钟偏移样本".to_string());
        }
        if stats.jitter_us > self.config.max_rtt_us / 2 {
            warnings.push(format!("网络抖动偏高: {} 微秒", stats.jitter_us));
        }
        if self.clock_regression_count > 0 {
            warnings.push(format!(
                "已拦截 {} 次时钟回退事件",
                self.clock_regression_count
            ));
        }
        let is_synced = active_peers > 1 && stats.sample_count > 0;
        let summary = format!(
            "会话 {} 在线节点 {} 个，当前速度 {:.2} BPM，时钟中位偏移 {} 微秒，中位往返时延 {} 微秒",
            self.session_id,
            active_peers,
            self.timeline.bpm,
            stats.median_offset_us,
            stats.median_rtt_us
        );
        Ok(LinkDiagnosticReport {
            summary,
            active_peers,
            pruned_ghost_count: self.pruned_ghost_count,
            conflict_count: self.conflict_count,
            clamped_event_count: self.clamped_event_count,
            clock_regression_count: self.clock_regression_count,
            median_offset_us: stats.median_offset_us,
            median_rtt_us: stats.median_rtt_us,
            is_synced,
            warnings,
            recent_events: self.events.clone(),
        })
    }

    pub fn drain_events(&mut self) -> Vec<SyncEvent> {
        std::mem::take(&mut self.events)
    }
}

#[cfg(test)]
mod tests;
