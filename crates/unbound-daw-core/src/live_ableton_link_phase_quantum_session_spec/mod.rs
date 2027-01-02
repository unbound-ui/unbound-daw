use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 999.0;
const MIN_QUANTUM_BEATS: f64 = 1.0;
const MAX_QUANTUM_BEATS: f64 = 64.0;
const DEFAULT_QUANTUM_BEATS: f64 = 4.0;
const DEFAULT_TEMPO_BPM: f64 = 120.0;
const DEFAULT_OFFSET_WINDOW: usize = 5;
const MAX_VALID_RTT_US: i64 = 500_000;
const DEFAULT_HEARTBEAT_TIMEOUT_US: i64 = 5_000_000;
const MICROS_PER_MINUTE: f64 = 60_000_000.0;
const DEFAULT_PHASE_TOLERANCE_BEATS: f64 = 0.000_1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkSpecError {
    InvalidNodeId(String),
    InvalidTempo(String),
    InvalidQuantum(String),
    InvalidWindowSize(usize),
    InvalidTimeout(i64),
    InvalidRtt(i64),
    PeerNotFound(String),
    DuplicatePeer(String),
    StartStopDisabled,
    EmptySampleWindow(String),
    InvalidTimestamp(String),
}

impl fmt::Display for LinkSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNodeId(id) => write!(f, "节点标识无效：{id}"),
            Self::InvalidTempo(msg) => write!(f, "节拍速度无效：{msg}"),
            Self::InvalidQuantum(msg) => write!(f, "拍组周期无效：{msg}"),
            Self::InvalidWindowSize(size) => {
                write!(f, "时钟偏移滤波窗口大小必须为正整数，当前为：{size}")
            }
            Self::InvalidTimeout(timeout) => {
                write!(f, "心跳超时阈值必须大于零微秒，当前为：{timeout}")
            }
            Self::InvalidRtt(rtt) => {
                write!(f, "往返延迟超出有效范围，当前为：{rtt} 微秒")
            }
            Self::PeerNotFound(id) => write!(f, "未找到对端节点：{id}"),
            Self::DuplicatePeer(id) => write!(f, "对端节点已存在于会话中：{id}"),
            Self::StartStopDisabled => write!(f, "当前会话未启用起停同步"),
            Self::EmptySampleWindow(id) => write!(f, "对端节点尚无有效时钟偏移样本：{id}"),
            Self::InvalidTimestamp(msg) => write!(f, "时间戳无效：{msg}"),
        }
    }
}

impl std::error::Error for LinkSpecError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PeerId(String);

impl PeerId {
    pub fn new(raw: impl Into<String>) -> Result<Self, LinkSpecError> {
        let value = raw.into();
        let trimmed = value.trim();
        if trimmed.is_empty() || trimmed.len() > 64 {
            return Err(LinkSpecError::InvalidNodeId(value));
        }
        if !trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == ':')
        {
            return Err(LinkSpecError::InvalidNodeId(value));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PeerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockOffsetSample {
    pub local_send_us: i64,
    pub peer_recv_us: i64,
    pub peer_send_us: i64,
    pub local_recv_us: i64,
}

impl ClockOffsetSample {
    pub fn evaluate(&self) -> Result<(i64, i64), LinkSpecError> {
        if self.local_recv_us < self.local_send_us || self.peer_send_us < self.peer_recv_us {
            return Err(LinkSpecError::InvalidTimestamp(
                "接收时间不得早于发送时间".to_string(),
            ));
        }
        let local_span = self.local_recv_us - self.local_send_us;
        let peer_span = self.peer_send_us - self.peer_recv_us;
        let rtt_us = local_span - peer_span;
        if !(0..=MAX_VALID_RTT_US).contains(&rtt_us) {
            return Err(LinkSpecError::InvalidRtt(rtt_us));
        }
        let leg_a = self.peer_recv_us.saturating_sub(self.local_send_us);
        let leg_b = self.peer_send_us.saturating_sub(self.local_recv_us);
        let offset_us = leg_a / 2 + leg_b / 2 + (leg_a % 2 + leg_b % 2) / 2;
        Ok((offset_us, rtt_us))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockOffsetFilter {
    window_size: usize,
    offsets_us: Vec<i64>,
    last_rtt_us: Option<i64>,
}

impl ClockOffsetFilter {
    pub fn new(window_size: usize) -> Result<Self, LinkSpecError> {
        if window_size == 0 || window_size > 64 {
            return Err(LinkSpecError::InvalidWindowSize(window_size));
        }
        Ok(Self {
            window_size,
            offsets_us: Vec::with_capacity(window_size),
            last_rtt_us: None,
        })
    }

    pub fn push_sample(&mut self, sample: ClockOffsetSample) -> Result<i64, LinkSpecError> {
        let (offset_us, rtt_us) = sample.evaluate()?;
        if self.offsets_us.len() == self.window_size {
            self.offsets_us.remove(0);
        }
        self.offsets_us.push(offset_us);
        self.last_rtt_us = Some(rtt_us);
        match self.median_offset_us() {
            Some(value) => Ok(value),
            None => Err(LinkSpecError::InvalidTimestamp(
                "中位数滤波结果为空".to_string(),
            )),
        }
    }

    pub fn median_offset_us(&self) -> Option<i64> {
        if self.offsets_us.is_empty() {
            return None;
        }
        let mut sorted = self.offsets_us.clone();
        sorted.sort_unstable();
        let mid = sorted.len() / 2;
        if sorted.len() % 2 == 1 {
            Some(sorted[mid])
        } else {
            let left = sorted[mid - 1];
            let right = sorted[mid];
            Some(left / 2 + right / 2 + (left % 2 + right % 2) / 2)
        }
    }

    pub fn sample_count(&self) -> usize {
        self.offsets_us.len()
    }

    pub fn last_rtt_us(&self) -> Option<i64> {
        self.last_rtt_us
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct WriteStamp {
    pub wall_time_us: i64,
    pub lamport_ts: u64,
}

impl WriteStamp {
    pub fn new(wall_time_us: i64, lamport_ts: u64) -> Self {
        Self {
            wall_time_us,
            lamport_ts,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoProposal {
    pub peer_id: PeerId,
    pub tempo_bpm: f64,
    pub stamp: WriteStamp,
    pub effective_time_us: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportProposal {
    pub peer_id: PeerId,
    pub is_playing: bool,
    pub stamp: WriteStamp,
    pub target_time_us: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartStopMode {
    Immediate,
    NextBoundary,
    NearestBoundary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArbitrationDecision {
    AcceptedRemote,
    RejectedStale,
    AcceptedTieBreak,
    RejectedTieBreak,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionMergeOutcome {
    pub decision: ArbitrationDecision,
    pub winning_peer: PeerId,
    pub applied_tempo_bpm: f64,
    pub applied_stamp: WriteStamp,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransportMergeOutcome {
    pub decision: ArbitrationDecision,
    pub winning_peer: PeerId,
    pub applied_playing: bool,
    pub applied_stamp: WriteStamp,
    pub scheduled_time_us: i64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkPeerRecord {
    pub peer_id: PeerId,
    pub session_id: String,
    pub last_heartbeat_us: i64,
    pub offset_filter: ClockOffsetFilter,
    pub advertised_tempo_bpm: f64,
    pub advertised_playing: bool,
    pub quantum_beats: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledTransition {
    pub target_time_us: i64,
    pub target_beat: f64,
    pub target_phase: f64,
    pub is_playing: bool,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvictionReport {
    pub evicted_peers: Vec<PeerId>,
    pub remaining_peers: usize,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkSessionSnapshot {
    pub local_peer: PeerId,
    pub session_id: String,
    pub tempo_bpm: f64,
    pub quantum_beats: f64,
    pub is_playing: bool,
    pub start_stop_sync_enabled: bool,
    pub peer_offsets_us: BTreeMap<String, Option<i64>>,
    pub active_peer_ids: BTreeSet<String>,
    pub tempo_stamp: WriteStamp,
    pub transport_stamp: WriteStamp,
}

#[derive(Debug, Clone)]
pub struct LinkSessionSpec {
    local_peer: PeerId,
    session_id: String,
    tempo_bpm: f64,
    quantum_beats: f64,
    anchor_beat: f64,
    anchor_time_us: i64,
    is_playing: bool,
    start_stop_sync_enabled: bool,
    heartbeat_timeout_us: i64,
    offset_window_size: usize,
    tempo_stamp: WriteStamp,
    tempo_owner: PeerId,
    transport_stamp: WriteStamp,
    transport_owner: PeerId,
    peers: BTreeMap<PeerId, LinkPeerRecord>,
}

fn validate_tempo(tempo_bpm: f64) -> Result<f64, LinkSpecError> {
    if !tempo_bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&tempo_bpm) {
        return Err(LinkSpecError::InvalidTempo(format!(
            "速度必须在 {MIN_TEMPO_BPM:.1} 到 {MAX_TEMPO_BPM:.1} BPM 之间，当前为：{tempo_bpm}"
        )));
    }
    Ok(tempo_bpm)
}

fn validate_quantum(quantum_beats: f64) -> Result<f64, LinkSpecError> {
    if !quantum_beats.is_finite()
        || !(MIN_QUANTUM_BEATS..=MAX_QUANTUM_BEATS).contains(&quantum_beats)
    {
        return Err(LinkSpecError::InvalidQuantum(format!(
            "拍组周期必须在 {MIN_QUANTUM_BEATS:.1} 到 {MAX_QUANTUM_BEATS:.1} 拍之间，当前为：{quantum_beats}"
        )));
    }
    Ok(quantum_beats)
}

fn compare_lww(
    candidate_stamp: WriteStamp,
    candidate_peer: &PeerId,
    current_stamp: WriteStamp,
    current_peer: &PeerId,
) -> ArbitrationDecision {
    match candidate_stamp.cmp(&current_stamp) {
        std::cmp::Ordering::Greater => ArbitrationDecision::AcceptedRemote,
        std::cmp::Ordering::Less => ArbitrationDecision::RejectedStale,
        std::cmp::Ordering::Equal => {
            if candidate_peer >= current_peer {
                ArbitrationDecision::AcceptedTieBreak
            } else {
                ArbitrationDecision::RejectedTieBreak
            }
        }
    }
}

impl LinkSessionSpec {
    pub fn default_session_id() -> &'static str {
        "link-lan-default"
    }

    pub fn default_tempo_bpm() -> f64 {
        DEFAULT_TEMPO_BPM
    }

    pub fn default_quantum_beats() -> f64 {
        DEFAULT_QUANTUM_BEATS
    }

    pub fn new(
        local_peer: PeerId,
        session_id: impl Into<String>,
        tempo_bpm: f64,
        quantum_beats: f64,
        anchor_time_us: i64,
    ) -> Result<Self, LinkSpecError> {
        let tempo = validate_tempo(tempo_bpm)?;
        let quantum = validate_quantum(quantum_beats)?;
        let session = session_id.into();
        let trimmed = session.trim();
        if trimmed.is_empty() {
            return Err(LinkSpecError::InvalidNodeId("会话标识不能为空".to_string()));
        }
        let initial_stamp = WriteStamp::new(anchor_time_us, 0);
        let owner = local_peer.clone();
        Ok(Self {
            local_peer,
            session_id: trimmed.to_string(),
            tempo_bpm: tempo,
            quantum_beats: quantum,
            anchor_beat: 0.0,
            anchor_time_us,
            is_playing: false,
            start_stop_sync_enabled: true,
            heartbeat_timeout_us: DEFAULT_HEARTBEAT_TIMEOUT_US,
            offset_window_size: DEFAULT_OFFSET_WINDOW,
            tempo_stamp: initial_stamp,
            tempo_owner: owner.clone(),
            transport_stamp: initial_stamp,
            transport_owner: owner,
            peers: BTreeMap::new(),
        })
    }

    pub fn set_heartbeat_timeout_us(&mut self, timeout_us: i64) -> Result<(), LinkSpecError> {
        if timeout_us <= 0 {
            return Err(LinkSpecError::InvalidTimeout(timeout_us));
        }
        self.heartbeat_timeout_us = timeout_us;
        Ok(())
    }

    pub fn set_offset_window_size(&mut self, window_size: usize) -> Result<(), LinkSpecError> {
        if window_size == 0 || window_size > 64 {
            return Err(LinkSpecError::InvalidWindowSize(window_size));
        }
        self.offset_window_size = window_size;
        Ok(())
    }

    pub fn set_start_stop_sync_enabled(&mut self, enabled: bool) {
        self.start_stop_sync_enabled = enabled;
    }

    pub fn join_peer(
        &mut self,
        peer_id: PeerId,
        now_us: i64,
        advertised_tempo_bpm: f64,
        advertised_playing: bool,
        quantum_beats: f64,
    ) -> Result<String, LinkSpecError> {
        let tempo = validate_tempo(advertised_tempo_bpm)?;
        let quantum = validate_quantum(quantum_beats)?;
        if self.peers.contains_key(&peer_id) || peer_id == self.local_peer {
            return Err(LinkSpecError::DuplicatePeer(peer_id.to_string()));
        }
        let filter = ClockOffsetFilter::new(self.offset_window_size)?;
        let id_text = peer_id.to_string();
        let record = LinkPeerRecord {
            peer_id: peer_id.clone(),
            session_id: self.session_id.clone(),
            last_heartbeat_us: now_us,
            offset_filter: filter,
            advertised_tempo_bpm: tempo,
            advertised_playing,
            quantum_beats: quantum,
        };
        self.peers.insert(peer_id, record);
        Ok(format!(
            "节点 {id_text} 已加入会话 {}（当前在线对端：{}）",
            self.session_id,
            self.peers.len()
        ))
    }

    pub fn leave_peer(&mut self, peer_id: &PeerId) -> Result<String, LinkSpecError> {
        match self.peers.remove(peer_id) {
            Some(_) => Ok(format!(
                "节点 {peer_id} 已主动退出会话 {}（剩余在线对端：{}）",
                self.session_id,
                self.peers.len()
            )),
            None => Err(LinkSpecError::PeerNotFound(peer_id.to_string())),
        }
    }

    pub fn record_peer_heartbeat(
        &mut self,
        peer_id: &PeerId,
        now_us: i64,
        sample: Option<ClockOffsetSample>,
    ) -> Result<Option<i64>, LinkSpecError> {
        let record = self
            .peers
            .get_mut(peer_id)
            .ok_or_else(|| LinkSpecError::PeerNotFound(peer_id.to_string()))?;
        record.last_heartbeat_us = now_us;
        match sample {
            Some(s) => {
                let median = record.offset_filter.push_sample(s)?;
                Ok(Some(median))
            }
            None => Ok(record.offset_filter.median_offset_us()),
        }
    }

    pub fn peer_clock_offset_us(&self, peer_id: &PeerId) -> Result<i64, LinkSpecError> {
        let record = self
            .peers
            .get(peer_id)
            .ok_or_else(|| LinkSpecError::PeerNotFound(peer_id.to_string()))?;
        record
            .offset_filter
            .median_offset_us()
            .ok_or_else(|| LinkSpecError::EmptySampleWindow(peer_id.to_string()))
    }

    pub fn beat_at_time(&self, time_us: i64) -> f64 {
        let delta_us = (time_us - self.anchor_time_us) as f64;
        self.anchor_beat + delta_us * (self.tempo_bpm / MICROS_PER_MINUTE)
    }

    pub fn time_at_beat(&self, beat: f64) -> i64 {
        let delta_beats = beat - self.anchor_beat;
        let delta_us = delta_beats * (MICROS_PER_MINUTE / self.tempo_bpm);
        self.anchor_time_us + delta_us.round() as i64
    }

    pub fn phase_at_time(&self, time_us: i64) -> f64 {
        self.beat_at_time(time_us).rem_euclid(self.quantum_beats)
    }

    pub fn request_beat_at_time(&mut self, target_beat: f64, time_us: i64) {
        let current_phase = self.phase_at_time(time_us);
        let target_phase = target_beat.rem_euclid(self.quantum_beats);
        let mut phase_delta = target_phase - current_phase;
        let half = self.quantum_beats * 0.5;
        if phase_delta > half {
            phase_delta -= self.quantum_beats;
        } else if phase_delta < -half {
            phase_delta += self.quantum_beats;
        }
        let aligned_beat = self.beat_at_time(time_us) + phase_delta;
        self.anchor_beat = aligned_beat;
        self.anchor_time_us = time_us;
    }

    pub fn force_beat_at_time(&mut self, target_beat: f64, time_us: i64) {
        self.anchor_beat = target_beat;
        self.anchor_time_us = time_us;
    }

    pub fn next_quantum_boundary_time_us(&self, now_us: i64) -> i64 {
        let current_phase = self.phase_at_time(now_us);
        let beats_to_next = if current_phase <= DEFAULT_PHASE_TOLERANCE_BEATS {
            0.0
        } else {
            self.quantum_beats - current_phase
        };
        let target_beat = self.beat_at_time(now_us) + beats_to_next;
        self.time_at_beat(target_beat)
    }

    pub fn nearest_quantum_boundary_time_us(&self, now_us: i64) -> i64 {
        let current_phase = self.phase_at_time(now_us);
        let current_beat = self.beat_at_time(now_us);
        let half = self.quantum_beats * 0.5;
        let target_beat = if current_phase <= half {
            current_beat - current_phase
        } else {
            current_beat + (self.quantum_beats - current_phase)
        };
        self.time_at_beat(target_beat)
    }

    pub fn schedule_transition(
        &mut self,
        now_us: i64,
        is_playing: bool,
        mode: StartStopMode,
        stamp: WriteStamp,
    ) -> Result<ScheduledTransition, LinkSpecError> {
        if !self.start_stop_sync_enabled {
            return Err(LinkSpecError::StartStopDisabled);
        }
        let target_time_us = match mode {
            StartStopMode::Immediate => now_us,
            StartStopMode::NextBoundary => self.next_quantum_boundary_time_us(now_us),
            StartStopMode::NearestBoundary => self.nearest_quantum_boundary_time_us(now_us),
        };
        let target_beat = self.beat_at_time(target_time_us);
        let target_phase = self.phase_at_time(target_time_us);
        self.is_playing = is_playing;
        self.transport_stamp = stamp;
        self.transport_owner = self.local_peer.clone();
        let action_label = if is_playing { "起播" } else { "停止" };
        let mode_label = match mode {
            StartStopMode::Immediate => "立即执行",
            StartStopMode::NextBoundary => "下一拍组边界对齐",
            StartStopMode::NearestBoundary => "最近拍组边界对齐",
        };
        Ok(ScheduledTransition {
            target_time_us,
            target_beat,
            target_phase,
            is_playing,
            message: format!(
                "已调度{action_label}（{mode_label}），目标时间：{target_time_us} 微秒，目标拍位：{target_beat:.4}"
            ),
        })
    }

    pub fn merge_tempo_proposal(
        &mut self,
        proposal: TempoProposal,
    ) -> Result<SessionMergeOutcome, LinkSpecError> {
        let tempo = validate_tempo(proposal.tempo_bpm)?;
        let decision = compare_lww(
            proposal.stamp,
            &proposal.peer_id,
            self.tempo_stamp,
            &self.tempo_owner,
        );
        let accepted = matches!(
            decision,
            ArbitrationDecision::AcceptedRemote | ArbitrationDecision::AcceptedTieBreak
        );
        if accepted {
            let beat_at_effective = self.beat_at_time(proposal.effective_time_us);
            self.anchor_beat = beat_at_effective;
            self.anchor_time_us = proposal.effective_time_us;
            self.tempo_bpm = tempo;
            self.tempo_stamp = proposal.stamp;
            self.tempo_owner = proposal.peer_id.clone();
        }
        if let Some(peer) = self.peers.get_mut(&proposal.peer_id) {
            peer.advertised_tempo_bpm = tempo;
        }
        let message = match decision {
            ArbitrationDecision::AcceptedRemote => format!(
                "采纳节点 {} 的速度变更：{:.2} BPM（时间戳领先）",
                proposal.peer_id, self.tempo_bpm
            ),
            ArbitrationDecision::AcceptedTieBreak => format!(
                "采纳节点 {} 的速度变更：{:.2} BPM（并发同戳，节点标识仲裁胜出）",
                proposal.peer_id, self.tempo_bpm
            ),
            ArbitrationDecision::RejectedStale => format!(
                "忽略节点 {} 的过期速度变更，保留节点 {} 的 {:.2} BPM",
                proposal.peer_id, self.tempo_owner, self.tempo_bpm
            ),
            ArbitrationDecision::RejectedTieBreak => format!(
                "并发同戳冲突，保留节点 {} 的 {:.2} BPM，拒绝节点 {}",
                self.tempo_owner, self.tempo_bpm, proposal.peer_id
            ),
        };
        Ok(SessionMergeOutcome {
            decision,
            winning_peer: self.tempo_owner.clone(),
            applied_tempo_bpm: self.tempo_bpm,
            applied_stamp: self.tempo_stamp,
            message,
        })
    }

    pub fn merge_transport_proposal(
        &mut self,
        proposal: TransportProposal,
    ) -> Result<TransportMergeOutcome, LinkSpecError> {
        if !self.start_stop_sync_enabled {
            return Err(LinkSpecError::StartStopDisabled);
        }
        let decision = compare_lww(
            proposal.stamp,
            &proposal.peer_id,
            self.transport_stamp,
            &self.transport_owner,
        );
        let accepted = matches!(
            decision,
            ArbitrationDecision::AcceptedRemote | ArbitrationDecision::AcceptedTieBreak
        );
        if accepted {
            self.is_playing = proposal.is_playing;
            self.transport_stamp = proposal.stamp;
            self.transport_owner = proposal.peer_id.clone();
        }
        if let Some(peer) = self.peers.get_mut(&proposal.peer_id) {
            peer.advertised_playing = proposal.is_playing;
        }
        let state_label = if self.is_playing { "播放" } else { "停止" };
        let message = match decision {
            ArbitrationDecision::AcceptedRemote => format!(
                "采纳节点 {} 的传输状态变更：{state_label}",
                proposal.peer_id
            ),
            ArbitrationDecision::AcceptedTieBreak => format!(
                "并发同戳仲裁胜出，采纳节点 {} 的传输状态：{state_label}",
                proposal.peer_id
            ),
            ArbitrationDecision::RejectedStale => format!(
                "忽略节点 {} 的过期传输状态，维持节点 {} 的{state_label}状态",
                proposal.peer_id, self.transport_owner
            ),
            ArbitrationDecision::RejectedTieBreak => format!(
                "并发同戳冲突，维持节点 {} 的{state_label}状态",
                self.transport_owner
            ),
        };
        Ok(TransportMergeOutcome {
            decision,
            winning_peer: self.transport_owner.clone(),
            applied_playing: self.is_playing,
            applied_stamp: self.transport_stamp,
            scheduled_time_us: proposal.target_time_us,
            message,
        })
    }

    pub fn evict_stale_peers(&mut self, now_us: i64) -> EvictionReport {
        let mut evicted_peers = Vec::new();
        let timeout_us = self.heartbeat_timeout_us;
        for (peer_id, record) in &self.peers {
            if now_us.saturating_sub(record.last_heartbeat_us) > timeout_us {
                evicted_peers.push(peer_id.clone());
            }
        }
        for peer_id in &evicted_peers {
            self.peers.remove(peer_id);
        }
        let remaining_peers = self.peers.len();
        let message = if evicted_peers.is_empty() {
            format!("心跳巡检完成：无超时节点，在线对端共 {remaining_peers} 个")
        } else {
            let names: Vec<String> = evicted_peers.iter().map(PeerId::to_string).collect();
            format!(
                "已清理 {} 个心跳超时节点（{}），剩余在线对端 {remaining_peers} 个",
                evicted_peers.len(),
                names.join("、")
            )
        };
        EvictionReport {
            evicted_peers,
            remaining_peers,
            message,
        }
    }

    pub fn snapshot(&self) -> LinkSessionSnapshot {
        let mut peer_offsets_us = BTreeMap::new();
        let mut active_peer_ids = BTreeSet::new();
        active_peer_ids.insert(self.local_peer.to_string());
        for (peer_id, record) in &self.peers {
            let key = peer_id.to_string();
            peer_offsets_us.insert(key.clone(), record.offset_filter.median_offset_us());
            active_peer_ids.insert(key);
        }
        LinkSessionSnapshot {
            local_peer: self.local_peer.clone(),
            session_id: self.session_id.clone(),
            tempo_bpm: self.tempo_bpm,
            quantum_beats: self.quantum_beats,
            is_playing: self.is_playing,
            start_stop_sync_enabled: self.start_stop_sync_enabled,
            peer_offsets_us,
            active_peer_ids,
            tempo_stamp: self.tempo_stamp,
            transport_stamp: self.transport_stamp,
        }
    }

    pub fn active_peer_count(&self) -> usize {
        self.peers.len() + 1
    }

    pub fn remote_peer_count(&self) -> usize {
        self.peers.len()
    }

    pub fn tempo_bpm(&self) -> f64 {
        self.tempo_bpm
    }

    pub fn quantum_beats(&self) -> f64 {
        self.quantum_beats
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing
    }
}

#[cfg(test)]
mod tests;
