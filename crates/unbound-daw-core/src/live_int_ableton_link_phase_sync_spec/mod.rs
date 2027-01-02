use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MICROS_PER_MINUTE: f64 = 60_000_000.0;
const MICROS_PER_SECOND: f64 = 1_000_000.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub struct LinkSessionPolicy {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub min_quantum: f64,
    pub max_quantum: f64,
    pub max_phase_error_beats: f64,
    pub hard_jump_threshold_beats: f64,
    pub max_tempo_correction_pct: f64,
    pub catchup_gain_per_sec: f64,
    pub max_peer_timeout_us: u64,
    pub max_network_rtt_us: u64,
    pub max_peers: usize,
    pub require_quantum_match: bool,
}

impl Default for LinkSessionPolicy {
    fn default() -> Self {
        Self {
            min_bpm: 20.0,
            max_bpm: 999.0,
            min_quantum: 1.0,
            max_quantum: 64.0,
            max_phase_error_beats: 0.005,
            hard_jump_threshold_beats: 0.5,
            max_tempo_correction_pct: 4.0,
            catchup_gain_per_sec: 2.0,
            max_peer_timeout_us: 5_000_000,
            max_network_rtt_us: 250_000,
            max_peers: 64,
            require_quantum_match: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LinkSyncError {
    InvalidPolicy(String),
    InvalidTempo {
        bpm: f64,
    },
    InvalidQuantum {
        quantum: f64,
    },
    InvalidBeatValue {
        beats: f64,
    },
    InvalidStepDuration {
        dt_us: u64,
    },
    InvalidClockSample {
        reason: String,
    },
    InvalidPeerId,
    DuplicatePeer {
        peer_id: u64,
    },
    PeerNotFound {
        peer_id: u64,
    },
    TooManyPeers {
        count: usize,
        limit: usize,
    },
    QuantumMismatch {
        local_quantum: f64,
        remote_quantum: f64,
    },
    NoActivePeers,
}

impl fmt::Display for LinkSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(reason) => write!(f, "会话同步策略非法：{reason}"),
            Self::InvalidTempo { bpm } => write!(f, "速度值超出合法范围或非有限数：{bpm}"),
            Self::InvalidQuantum { quantum } => {
                write!(f, "小节拍数 Quantum 非法或非有限数：{quantum}")
            }
            Self::InvalidBeatValue { beats } => write!(f, "节拍值非有限数：{beats}"),
            Self::InvalidStepDuration { dt_us } => {
                write!(f, "步进时长必须大于零微秒，当前值：{dt_us}")
            }
            Self::InvalidClockSample { reason } => write!(f, "时钟采样数据非法：{reason}"),
            Self::InvalidPeerId => write!(f, "对等节点标识不能为零"),
            Self::DuplicatePeer { peer_id } => {
                write!(f, "对等节点标识重复注册：{peer_id}")
            }
            Self::PeerNotFound { peer_id } => write!(f, "未找到指定对等节点：{peer_id}"),
            Self::TooManyPeers { count, limit } => {
                write!(f, "对等节点数量超出上限：当前 {count}，上限 {limit}")
            }
            Self::QuantumMismatch {
                local_quantum,
                remote_quantum,
            } => write!(
                f,
                "Quantum 小节边界不匹配：本地 {local_quantum}，远端 {remote_quantum}"
            ),
            Self::NoActivePeers => write!(f, "当前局域网会话中无可用在线对等节点"),
        }
    }
}

impl std::error::Error for LinkSyncError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkSyncMode {
    Locked,
    GradualCatchUp,
    QuantumSnap,
    HoldLocal,
}

impl LinkSyncMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Locked => "相位已锁定",
            Self::GradualCatchUp => "渐进速度追赶",
            Self::QuantumSnap => "小节边界对齐跳转",
            Self::HoldLocal => "保持本地节拍",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkTimeline {
    pub tempo_bpm: f64,
    pub beat_origin: f64,
    pub time_origin_us: i64,
}

impl LinkTimeline {
    pub fn new(
        tempo_bpm: f64,
        beat_origin: f64,
        time_origin_us: i64,
        policy: &LinkSessionPolicy,
    ) -> Result<Self, LinkSyncError> {
        validate_tempo(tempo_bpm, policy)?;
        if !beat_origin.is_finite() {
            return Err(LinkSyncError::InvalidBeatValue { beats: beat_origin });
        }
        Ok(Self {
            tempo_bpm,
            beat_origin,
            time_origin_us,
        })
    }

    pub fn beat_at_time(&self, time_us: i64) -> f64 {
        let elapsed_us = (time_us as i128).saturating_sub(self.time_origin_us as i128) as f64;
        self.beat_origin + elapsed_us * (self.tempo_bpm / MICROS_PER_MINUTE)
    }

    pub fn time_at_beat(&self, beat: f64) -> Result<i64, LinkSyncError> {
        if !beat.is_finite() {
            return Err(LinkSyncError::InvalidBeatValue { beats: beat });
        }
        if !self.tempo_bpm.is_finite() || self.tempo_bpm <= 0.0 {
            return Err(LinkSyncError::InvalidTempo {
                bpm: self.tempo_bpm,
            });
        }
        let delta_beats = beat - self.beat_origin;
        let delta_us = delta_beats * (MICROS_PER_MINUTE / self.tempo_bpm);
        if !delta_us.is_finite() {
            return Err(LinkSyncError::InvalidClockSample {
                reason: "节拍换算时间戳溢出".to_string(),
            });
        }
        let target = (self.time_origin_us as f64) + delta_us.round();
        if target < (i64::MIN as f64) || target > (i64::MAX as f64) {
            return Err(LinkSyncError::InvalidClockSample {
                reason: "目标时间戳超出 64 位整数范围".to_string(),
            });
        }
        Ok(target as i64)
    }

    pub fn phase_at_time(&self, time_us: i64, quantum: f64) -> Result<f64, LinkSyncError> {
        let beat = self.beat_at_time(time_us);
        wrap_phase(beat, quantum)
    }

    pub fn next_quantum_boundary_beat(
        &self,
        beat: f64,
        quantum: f64,
    ) -> Result<f64, LinkSyncError> {
        if !beat.is_finite() {
            return Err(LinkSyncError::InvalidBeatValue { beats: beat });
        }
        if !quantum.is_finite() || quantum <= 0.0 {
            return Err(LinkSyncError::InvalidQuantum { quantum });
        }
        let phase = wrap_phase(beat, quantum)?;
        if phase <= 1e-9 {
            Ok(beat)
        } else {
            Ok(beat + (quantum - phase))
        }
    }

    pub fn next_quantum_boundary_time_us(
        &self,
        time_us: i64,
        quantum: f64,
    ) -> Result<i64, LinkSyncError> {
        let beat = self.beat_at_time(time_us);
        let next_beat = self.next_quantum_boundary_beat(beat, quantum)?;
        self.time_at_beat(next_beat)
    }

    pub fn beats_to_next_quantum(&self, beat: f64, quantum: f64) -> Result<f64, LinkSyncError> {
        let phase = wrap_phase(beat, quantum)?;
        if phase <= 1e-9 {
            Ok(0.0)
        } else {
            Ok(quantum - phase)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkPeerSnapshot {
    pub peer_id: u64,
    pub display_name: String,
    pub timeline: LinkTimeline,
    pub quantum: f64,
    pub rtt_us: u64,
    pub clock_offset_us: i64,
    pub last_seen_us: i64,
    pub is_playing: bool,
}

impl LinkPeerSnapshot {
    pub fn remote_time_from_local(&self, local_time_us: i64) -> i64 {
        local_time_us.saturating_add(self.clock_offset_us)
    }

    pub fn beat_at_local_time(&self, local_time_us: i64) -> f64 {
        let remote_time = self.remote_time_from_local(local_time_us);
        self.timeline.beat_at_time(remote_time)
    }

    pub fn phase_at_local_time(
        &self,
        local_time_us: i64,
        quantum: f64,
    ) -> Result<f64, LinkSyncError> {
        let beat = self.beat_at_local_time(local_time_us);
        wrap_phase(beat, quantum)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkConsensusSummary {
    pub consensus_tempo_bpm: f64,
    pub consensus_phase: f64,
    pub consensus_quantum: f64,
    pub active_peer_ids: BTreeSet<u64>,
    pub stale_peer_ids: BTreeSet<u64>,
    pub high_rtt_peer_ids: BTreeSet<u64>,
    pub peer_phase_errors: BTreeMap<u64, f64>,
    pub max_phase_spread_beats: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkAlignmentDecision {
    pub mode: LinkSyncMode,
    pub local_beat: f64,
    pub target_beat: f64,
    pub local_phase: f64,
    pub target_phase: f64,
    pub signed_phase_error_beats: f64,
    pub base_tempo_bpm: f64,
    pub adjusted_tempo_bpm: f64,
    pub tempo_delta_bpm: f64,
    pub next_local_boundary_us: i64,
    pub next_target_boundary_us: i64,
    pub boundary_delta_us: i64,
    pub estimated_converge_ms: u64,
    pub active_peer_count: usize,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkStartStopPlan {
    pub target_playing: bool,
    pub local_time_us: i64,
    pub launch_time_us: i64,
    pub launch_beat: f64,
    pub wait_us: u64,
    pub quantized_to_quantum: bool,
}

#[derive(Debug, Clone)]
pub struct LinkSessionRegistry {
    policy: LinkSessionPolicy,
    local_timeline: LinkTimeline,
    local_quantum: f64,
    local_playing: bool,
    peers: BTreeMap<u64, LinkPeerSnapshot>,
    diagnostics: Vec<String>,
}

pub fn validate_policy(policy: &LinkSessionPolicy) -> Result<(), LinkSyncError> {
    if !policy.min_bpm.is_finite()
        || !policy.max_bpm.is_finite()
        || policy.min_bpm <= 0.0
        || policy.min_bpm >= policy.max_bpm
    {
        return Err(LinkSyncError::InvalidPolicy(
            "速度上下界必须为有限正数且下界小于上界".to_string(),
        ));
    }
    if !policy.min_quantum.is_finite()
        || !policy.max_quantum.is_finite()
        || policy.min_quantum < 1.0
        || policy.min_quantum > policy.max_quantum
    {
        return Err(LinkSyncError::InvalidPolicy(
            "Quantum 上下界必须为有限数且不小于 1.0".to_string(),
        ));
    }
    if !policy.max_phase_error_beats.is_finite()
        || policy.max_phase_error_beats <= 0.0
        || policy.max_phase_error_beats >= 0.5
    {
        return Err(LinkSyncError::InvalidPolicy(
            "相位锁定容差必须位于 (0, 0.5) 拍之间".to_string(),
        ));
    }
    if !policy.hard_jump_threshold_beats.is_finite()
        || policy.hard_jump_threshold_beats <= policy.max_phase_error_beats
    {
        return Err(LinkSyncError::InvalidPolicy(
            "硬跳转阈值必须大于相位锁定容差且为有限数".to_string(),
        ));
    }
    if !policy.max_tempo_correction_pct.is_finite()
        || policy.max_tempo_correction_pct <= 0.0
        || policy.max_tempo_correction_pct > 25.0
    {
        return Err(LinkSyncError::InvalidPolicy(
            "渐进追赶最大速度修正百分比必须位于 (0, 25] 之间".to_string(),
        ));
    }
    if !policy.catchup_gain_per_sec.is_finite() || policy.catchup_gain_per_sec <= 0.0 {
        return Err(LinkSyncError::InvalidPolicy(
            "渐进追赶比例增益必须为有限正数".to_string(),
        ));
    }
    if policy.max_peer_timeout_us == 0 {
        return Err(LinkSyncError::InvalidPolicy(
            "节点超时时间必须大于零微秒".to_string(),
        ));
    }
    if policy.max_network_rtt_us == 0 {
        return Err(LinkSyncError::InvalidPolicy(
            "最大允许网络往返时延必须大于零微秒".to_string(),
        ));
    }
    if policy.max_peers == 0 {
        return Err(LinkSyncError::InvalidPolicy(
            "最大对等节点数量上限必须大于零".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_tempo(bpm: f64, policy: &LinkSessionPolicy) -> Result<(), LinkSyncError> {
    if !bpm.is_finite() || bpm < policy.min_bpm || bpm > policy.max_bpm {
        return Err(LinkSyncError::InvalidTempo { bpm });
    }
    Ok(())
}

pub fn validate_quantum(quantum: f64, policy: &LinkSessionPolicy) -> Result<(), LinkSyncError> {
    if !quantum.is_finite() || quantum < policy.min_quantum || quantum > policy.max_quantum {
        return Err(LinkSyncError::InvalidQuantum { quantum });
    }
    Ok(())
}

pub fn wrap_phase(beats: f64, quantum: f64) -> Result<f64, LinkSyncError> {
    if !beats.is_finite() {
        return Err(LinkSyncError::InvalidBeatValue { beats });
    }
    if !quantum.is_finite() || quantum <= 0.0 {
        return Err(LinkSyncError::InvalidQuantum { quantum });
    }
    let raw = beats.rem_euclid(quantum);
    if raw >= quantum || (quantum - raw) <= 1e-12 {
        Ok(0.0)
    } else if raw.abs() <= 1e-12 {
        Ok(0.0)
    } else {
        Ok(raw)
    }
}

pub fn signed_phase_delta(
    local_phase: f64,
    target_phase: f64,
    quantum: f64,
) -> Result<f64, LinkSyncError> {
    let local_norm = wrap_phase(local_phase, quantum)?;
    let target_norm = wrap_phase(target_phase, quantum)?;
    let mut delta = target_norm - local_norm;
    let half = quantum * 0.5;
    if delta > half {
        delta -= quantum;
    } else if delta < -half {
        delta += quantum;
    }
    Ok(delta)
}

pub fn compute_circular_mean_phase(
    weighted_phases: &[(f64, f64)],
    quantum: f64,
) -> Result<f64, LinkSyncError> {
    if !quantum.is_finite() || quantum <= 0.0 {
        return Err(LinkSyncError::InvalidQuantum { quantum });
    }
    if weighted_phases.is_empty() {
        return Err(LinkSyncError::NoActivePeers);
    }
    let tau = core::f64::consts::TAU;
    let mut sum_sin = 0.0;
    let mut sum_cos = 0.0;
    let mut total_weight = 0.0;
    for &(phase, weight) in weighted_phases {
        if !phase.is_finite() || !weight.is_finite() || weight <= 0.0 {
            return Err(LinkSyncError::InvalidClockSample {
                reason: "圆周均值输入的相位或权重非法".to_string(),
            });
        }
        let norm = wrap_phase(phase, quantum)?;
        let angle = (norm / quantum) * tau;
        sum_sin += weight * angle.sin();
        sum_cos += weight * angle.cos();
        total_weight += weight;
    }
    if total_weight <= 0.0 {
        return Err(LinkSyncError::NoActivePeers);
    }
    let mean_angle = sum_sin.atan2(sum_cos);
    let wrapped_angle = mean_angle.rem_euclid(tau);
    wrap_phase((wrapped_angle / tau) * quantum, quantum)
}

pub fn compute_catchup_tempo(
    base_tempo_bpm: f64,
    signed_phase_error_beats: f64,
    policy: &LinkSessionPolicy,
) -> Result<f64, LinkSyncError> {
    validate_tempo(base_tempo_bpm, policy)?;
    if !signed_phase_error_beats.is_finite() {
        return Err(LinkSyncError::InvalidBeatValue {
            beats: signed_phase_error_beats,
        });
    }
    if signed_phase_error_beats.abs() <= policy.max_phase_error_beats {
        return Ok(base_tempo_bpm);
    }
    let max_delta_bpm = base_tempo_bpm * (policy.max_tempo_correction_pct / 100.0);
    let desired_delta_bpm = signed_phase_error_beats * policy.catchup_gain_per_sec * 60.0;
    let clamped_delta = desired_delta_bpm.clamp(-max_delta_bpm, max_delta_bpm);
    let adjusted = (base_tempo_bpm + clamped_delta).clamp(policy.min_bpm, policy.max_bpm);
    Ok(adjusted)
}

fn fnv1a_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= b as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_bytes(hash, &normalized.to_le_bytes());
}

fn fnv1a_u64(hash: &mut u64, value: u64) {
    fnv1a_bytes(hash, &value.to_le_bytes());
}

fn peer_weight_from_rtt(rtt_us: u64) -> f64 {
    1.0 / (1.0 + (rtt_us as f64) / 20_000.0)
}

impl LinkSessionRegistry {
    pub fn new(
        policy: LinkSessionPolicy,
        local_timeline: LinkTimeline,
        local_quantum: f64,
    ) -> Result<Self, LinkSyncError> {
        validate_policy(&policy)?;
        validate_tempo(local_timeline.tempo_bpm, &policy)?;
        validate_quantum(local_quantum, &policy)?;
        Ok(Self {
            policy,
            local_timeline,
            local_quantum,
            local_playing: false,
            peers: BTreeMap::new(),
            diagnostics: Vec::new(),
        })
    }

    pub fn policy(&self) -> &LinkSessionPolicy {
        &self.policy
    }

    pub fn local_timeline(&self) -> LinkTimeline {
        self.local_timeline
    }

    pub fn local_quantum(&self) -> f64 {
        self.local_quantum
    }

    pub fn is_local_playing(&self) -> bool {
        self.local_playing
    }

    pub fn peer_count(&self) -> usize {
        self.peers.len()
    }

    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    pub fn clear_diagnostics(&mut self) {
        self.diagnostics.clear();
    }

    pub fn set_local_playing(&mut self, playing: bool) {
        self.local_playing = playing;
    }

    pub fn set_local_quantum(&mut self, quantum: f64) -> Result<(), LinkSyncError> {
        validate_quantum(quantum, &self.policy)?;
        self.local_quantum = quantum;
        Ok(())
    }

    pub fn set_local_tempo(&mut self, bpm: f64, now_us: i64) -> Result<(), LinkSyncError> {
        validate_tempo(bpm, &self.policy)?;
        let current_beat = self.local_timeline.beat_at_time(now_us);
        self.local_timeline = LinkTimeline {
            tempo_bpm: bpm,
            beat_origin: current_beat,
            time_origin_us: now_us,
        };
        Ok(())
    }

    fn validate_peer_snapshot(&self, peer: &LinkPeerSnapshot) -> Result<(), LinkSyncError> {
        if peer.peer_id == 0 {
            return Err(LinkSyncError::InvalidPeerId);
        }
        validate_tempo(peer.timeline.tempo_bpm, &self.policy)?;
        validate_quantum(peer.quantum, &self.policy)?;
        if !peer.timeline.beat_origin.is_finite() {
            return Err(LinkSyncError::InvalidBeatValue {
                beats: peer.timeline.beat_origin,
            });
        }
        if self.policy.require_quantum_match && (peer.quantum - self.local_quantum).abs() > 1e-6 {
            return Err(LinkSyncError::QuantumMismatch {
                local_quantum: self.local_quantum,
                remote_quantum: peer.quantum,
            });
        }
        Ok(())
    }

    pub fn register_peer(&mut self, peer: LinkPeerSnapshot) -> Result<(), LinkSyncError> {
        self.validate_peer_snapshot(&peer)?;
        if self.peers.contains_key(&peer.peer_id) {
            return Err(LinkSyncError::DuplicatePeer {
                peer_id: peer.peer_id,
            });
        }
        if self.peers.len() >= self.policy.max_peers {
            return Err(LinkSyncError::TooManyPeers {
                count: self.peers.len() + 1,
                limit: self.policy.max_peers,
            });
        }
        if peer.rtt_us > self.policy.max_network_rtt_us {
            self.diagnostics.push(format!(
                "节点 {} 往返时延偏高：{} 微秒（上限 {} 微秒）",
                peer.peer_id, peer.rtt_us, self.policy.max_network_rtt_us
            ));
        }
        self.peers.insert(peer.peer_id, peer);
        Ok(())
    }

    pub fn update_peer(&mut self, peer: LinkPeerSnapshot) -> Result<(), LinkSyncError> {
        self.validate_peer_snapshot(&peer)?;
        if !self.peers.contains_key(&peer.peer_id) {
            return Err(LinkSyncError::PeerNotFound {
                peer_id: peer.peer_id,
            });
        }
        if peer.rtt_us > self.policy.max_network_rtt_us {
            self.diagnostics.push(format!(
                "节点 {} 更新时往返时延偏高：{} 微秒",
                peer.peer_id, peer.rtt_us
            ));
        }
        self.peers.insert(peer.peer_id, peer);
        Ok(())
    }

    pub fn remove_peer(&mut self, peer_id: u64) -> Result<LinkPeerSnapshot, LinkSyncError> {
        match self.peers.remove(&peer_id) {
            Some(peer) => Ok(peer),
            None => Err(LinkSyncError::PeerNotFound { peer_id }),
        }
    }

    pub fn prune_stale_peers(&mut self, now_us: i64) -> BTreeSet<u64> {
        let timeout = self.policy.max_peer_timeout_us as i128;
        let mut removed = BTreeSet::new();
        for (&peer_id, peer) in &self.peers {
            let age = (now_us as i128).saturating_sub(peer.last_seen_us as i128);
            if age > timeout {
                removed.insert(peer_id);
            }
        }
        for &peer_id in &removed {
            self.peers.remove(&peer_id);
            self.diagnostics
                .push(format!("已移除超时对等节点：{peer_id}"));
        }
        removed
    }

    pub fn compute_consensus(&self, now_us: i64) -> Result<LinkConsensusSummary, LinkSyncError> {
        let timeout = self.policy.max_peer_timeout_us as i128;
        let mut active_peer_ids = BTreeSet::new();
        let mut stale_peer_ids = BTreeSet::new();
        let mut high_rtt_peer_ids = BTreeSet::new();
        let mut weighted_phases = Vec::new();
        let mut weighted_tempo_sum = 0.0;
        let mut total_weight = 0.0;

        for (&peer_id, peer) in &self.peers {
            let age = (now_us as i128).saturating_sub(peer.last_seen_us as i128);
            if age > timeout {
                stale_peer_ids.insert(peer_id);
                continue;
            }
            if peer.rtt_us > self.policy.max_network_rtt_us {
                high_rtt_peer_ids.insert(peer_id);
                continue;
            }
            if self.policy.require_quantum_match && (peer.quantum - self.local_quantum).abs() > 1e-6
            {
                return Err(LinkSyncError::QuantumMismatch {
                    local_quantum: self.local_quantum,
                    remote_quantum: peer.quantum,
                });
            }
            let weight = peer_weight_from_rtt(peer.rtt_us);
            let phase = peer.phase_at_local_time(now_us, self.local_quantum)?;
            weighted_phases.push((phase, weight));
            weighted_tempo_sum += peer.timeline.tempo_bpm * weight;
            total_weight += weight;
            active_peer_ids.insert(peer_id);
        }

        if active_peer_ids.is_empty() || total_weight <= 0.0 {
            return Err(LinkSyncError::NoActivePeers);
        }

        let consensus_phase = compute_circular_mean_phase(&weighted_phases, self.local_quantum)?;
        let consensus_tempo_bpm =
            (weighted_tempo_sum / total_weight).clamp(self.policy.min_bpm, self.policy.max_bpm);

        let mut peer_phase_errors = BTreeMap::new();
        let mut max_phase_spread_beats = 0.0;
        for &peer_id in &active_peer_ids {
            if let Some(peer) = self.peers.get(&peer_id) {
                let phase = peer.phase_at_local_time(now_us, self.local_quantum)?;
                let delta = signed_phase_delta(consensus_phase, phase, self.local_quantum)?;
                peer_phase_errors.insert(peer_id, delta);
                let abs_delta = delta.abs();
                if abs_delta > max_phase_spread_beats {
                    max_phase_spread_beats = abs_delta;
                }
            }
        }

        Ok(LinkConsensusSummary {
            consensus_tempo_bpm,
            consensus_phase,
            consensus_quantum: self.local_quantum,
            active_peer_ids,
            stale_peer_ids,
            high_rtt_peer_ids,
            peer_phase_errors,
            max_phase_spread_beats,
        })
    }

    pub fn plan_alignment(&self, now_us: i64) -> Result<LinkAlignmentDecision, LinkSyncError> {
        let local_beat = self.local_timeline.beat_at_time(now_us);
        let local_phase = wrap_phase(local_beat, self.local_quantum)?;
        let next_local_boundary_us = self
            .local_timeline
            .next_quantum_boundary_time_us(now_us, self.local_quantum)?;

        let consensus = match self.compute_consensus(now_us) {
            Ok(summary) => summary,
            Err(LinkSyncError::NoActivePeers) => {
                let fingerprint = self.decision_fingerprint(
                    LinkSyncMode::HoldLocal,
                    local_phase,
                    local_phase,
                    self.local_timeline.tempo_bpm,
                    0,
                );
                return Ok(LinkAlignmentDecision {
                    mode: LinkSyncMode::HoldLocal,
                    local_beat,
                    target_beat: local_beat,
                    local_phase,
                    target_phase: local_phase,
                    signed_phase_error_beats: 0.0,
                    base_tempo_bpm: self.local_timeline.tempo_bpm,
                    adjusted_tempo_bpm: self.local_timeline.tempo_bpm,
                    tempo_delta_bpm: 0.0,
                    next_local_boundary_us,
                    next_target_boundary_us: next_local_boundary_us,
                    boundary_delta_us: 0,
                    estimated_converge_ms: 0,
                    active_peer_count: 0,
                    fingerprint,
                });
            }
            Err(err) => return Err(err),
        };

        let target_phase = consensus.consensus_phase;
        let err_beats = signed_phase_delta(local_phase, target_phase, self.local_quantum)?;
        let target_beat = local_beat + err_beats;
        let target_timeline = LinkTimeline {
            tempo_bpm: consensus.consensus_tempo_bpm,
            beat_origin: target_beat,
            time_origin_us: now_us,
        };
        let next_target_boundary_us =
            target_timeline.next_quantum_boundary_time_us(now_us, self.local_quantum)?;
        let boundary_delta_us = next_target_boundary_us.saturating_sub(next_local_boundary_us);

        let abs_err = err_beats.abs();
        let (mode, adjusted_tempo_bpm, estimated_converge_ms) =
            if abs_err <= self.policy.max_phase_error_beats {
                (LinkSyncMode::Locked, consensus.consensus_tempo_bpm, 0)
            } else if abs_err >= self.policy.hard_jump_threshold_beats {
                (LinkSyncMode::QuantumSnap, consensus.consensus_tempo_bpm, 0)
            } else {
                let adj =
                    compute_catchup_tempo(consensus.consensus_tempo_bpm, err_beats, &self.policy)?;
                let rate_bps = ((adj - consensus.consensus_tempo_bpm).abs()) / 60.0;
                let converge_ms = if rate_bps > 1e-9 {
                    ((abs_err / rate_bps) * 1000.0).round() as u64
                } else {
                    0
                };
                (LinkSyncMode::GradualCatchUp, adj, converge_ms)
            };

        let tempo_delta_bpm = adjusted_tempo_bpm - consensus.consensus_tempo_bpm;
        let fingerprint = self.decision_fingerprint(
            mode,
            local_phase,
            target_phase,
            adjusted_tempo_bpm,
            consensus.active_peer_ids.len(),
        );

        Ok(LinkAlignmentDecision {
            mode,
            local_beat,
            target_beat,
            local_phase,
            target_phase,
            signed_phase_error_beats: err_beats,
            base_tempo_bpm: consensus.consensus_tempo_bpm,
            adjusted_tempo_bpm,
            tempo_delta_bpm,
            next_local_boundary_us,
            next_target_boundary_us,
            boundary_delta_us,
            estimated_converge_ms,
            active_peer_count: consensus.active_peer_ids.len(),
            fingerprint,
        })
    }

    pub fn step_gradual_catchup(
        &mut self,
        now_us: i64,
        dt_us: u64,
    ) -> Result<LinkAlignmentDecision, LinkSyncError> {
        if dt_us == 0 {
            return Err(LinkSyncError::InvalidStepDuration { dt_us });
        }
        let decision = self.plan_alignment(now_us)?;
        match decision.mode {
            LinkSyncMode::HoldLocal => {}
            LinkSyncMode::Locked => {
                self.local_timeline = LinkTimeline {
                    tempo_bpm: decision.base_tempo_bpm,
                    beat_origin: decision.local_beat,
                    time_origin_us: now_us,
                };
            }
            LinkSyncMode::QuantumSnap => {
                self.local_timeline = LinkTimeline {
                    tempo_bpm: decision.base_tempo_bpm,
                    beat_origin: decision.target_beat,
                    time_origin_us: now_us,
                };
                self.diagnostics.push(format!(
                    "相位偏差过大（{:.4} 拍），执行小节边界对齐跳转",
                    decision.signed_phase_error_beats
                ));
            }
            LinkSyncMode::GradualCatchUp => {
                let dt_sec = (dt_us as f64) / MICROS_PER_SECOND;
                let max_beat_step =
                    (decision.adjusted_tempo_bpm - decision.base_tempo_bpm) / 60.0 * dt_sec;
                let remaining = decision.signed_phase_error_beats;
                let applied_beat_step = if remaining >= 0.0 {
                    max_beat_step.min(remaining)
                } else {
                    max_beat_step.max(remaining)
                };
                let next_beat_origin = decision.local_beat + applied_beat_step;
                let next_tempo =
                    if (remaining - applied_beat_step).abs() <= self.policy.max_phase_error_beats {
                        decision.base_tempo_bpm
                    } else {
                        decision.adjusted_tempo_bpm
                    };
                self.local_timeline = LinkTimeline {
                    tempo_bpm: next_tempo,
                    beat_origin: next_beat_origin,
                    time_origin_us: now_us,
                };
            }
        }
        Ok(decision)
    }

    pub fn plan_start_stop_sync(
        &self,
        now_us: i64,
        target_playing: bool,
        quantize_to_quantum: bool,
    ) -> Result<LinkStartStopPlan, LinkSyncError> {
        if !quantize_to_quantum {
            let beat = self.local_timeline.beat_at_time(now_us);
            return Ok(LinkStartStopPlan {
                target_playing,
                local_time_us: now_us,
                launch_time_us: now_us,
                launch_beat: beat,
                wait_us: 0,
                quantized_to_quantum: false,
            });
        }
        let launch_time_us = self
            .local_timeline
            .next_quantum_boundary_time_us(now_us, self.local_quantum)?;
        let launch_beat = self.local_timeline.beat_at_time(launch_time_us);
        let wait_us = if launch_time_us > now_us {
            (launch_time_us - now_us) as u64
        } else {
            0
        };
        Ok(LinkStartStopPlan {
            target_playing,
            local_time_us: now_us,
            launch_time_us,
            launch_beat,
            wait_us,
            quantized_to_quantum: true,
        })
    }

    pub fn session_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        fnv1a_f64(&mut hash, self.local_timeline.tempo_bpm);
        fnv1a_f64(&mut hash, self.local_timeline.beat_origin);
        fnv1a_u64(&mut hash, self.local_timeline.time_origin_us as u64);
        fnv1a_f64(&mut hash, self.local_quantum);
        fnv1a_u64(&mut hash, if self.local_playing { 1 } else { 0 });
        for (&peer_id, peer) in &self.peers {
            fnv1a_u64(&mut hash, peer_id);
            fnv1a_f64(&mut hash, peer.timeline.tempo_bpm);
            fnv1a_f64(&mut hash, peer.timeline.beat_origin);
            fnv1a_f64(&mut hash, peer.quantum);
            fnv1a_u64(&mut hash, peer.rtt_us);
            fnv1a_u64(&mut hash, peer.clock_offset_us as u64);
        }
        hash
    }

    fn decision_fingerprint(
        &self,
        mode: LinkSyncMode,
        local_phase: f64,
        target_phase: f64,
        adjusted_tempo_bpm: f64,
        active_peer_count: usize,
    ) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        let mode_code = match mode {
            LinkSyncMode::Locked => 1,
            LinkSyncMode::GradualCatchUp => 2,
            LinkSyncMode::QuantumSnap => 3,
            LinkSyncMode::HoldLocal => 4,
        };
        fnv1a_u64(&mut hash, mode_code);
        fnv1a_f64(&mut hash, local_phase);
        fnv1a_f64(&mut hash, target_phase);
        fnv1a_f64(&mut hash, adjusted_tempo_bpm);
        fnv1a_u64(&mut hash, active_peer_count as u64);
        hash
    }
}

#[cfg(test)]
mod tests;
