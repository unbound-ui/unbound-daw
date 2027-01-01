use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const MICROS_PER_MINUTE: f64 = 60_000_000.0;
const MAX_TEMPO_BPM: f64 = 999.0;
const MAX_IDENTIFIER_LEN: usize = 64;
const PHASE_BOUNDARY_EPSILON: f64 = 1e-9;
const DEFAULT_CLOCK_WINDOW_SIZE: usize = 11;
const DEFAULT_MAX_RTT_US: u64 = 50_000;
const DEFAULT_MAX_RTT_JITTER_US: f64 = 15_000.0;
const DEFAULT_PEER_TTL_US: u64 = 5_000_000;
const DEFAULT_QUANTUM: f64 = 4.0;

#[derive(Debug, Clone, PartialEq)]
pub enum LinkSyncError {
    InvalidTempo { bpm: f64 },
    InvalidQuantum { quantum: f64 },
    InvalidBeat { beat: f64 },
    TimeOutOfRange { beat: f64 },
    ClockRollback { previous_us: u64, current_us: u64 },
    RemoteClockRollback { recv_us: i64, send_us: i64 },
    InvalidPeerId { reason: &'static str },
    InvalidSessionId { reason: &'static str },
    RttExceeded { rtt_us: u64, max_rtt_us: u64 },
    RttJitterExceeded { jitter_us: f64, max_jitter_us: f64 },
    InvalidConfig { reason: &'static str },
    ForceBeatDeniedWithPeers { active_peers: usize },
    UnknownPeer { peer_id: String },
    MissingClockOffset { peer_id: String },
}

impl fmt::Display for LinkSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTempo { bpm } => {
                write!(
                    f,
                    "非法节拍速度：每分钟拍数必须为有限实数且大于 0 且不超过 999，当前值为 {bpm}"
                )
            }
            Self::InvalidQuantum { quantum } => {
                write!(
                    f,
                    "非法量子网格参数：必须为大于 0 的有限实数，当前值为 {quantum}"
                )
            }
            Self::InvalidBeat { beat } => {
                write!(f, "非法拍位数值：拍位必须为有限实数，当前值为 {beat}")
            }
            Self::TimeOutOfRange { beat } => {
                write!(
                    f,
                    "拍位换算时间溢出：拍位 {beat} 对应的微秒时间戳超出有效整数范围"
                )
            }
            Self::ClockRollback {
                previous_us,
                current_us,
            } => {
                write!(
                    f,
                    "检测到本地单调时钟回退：当前微秒时间 {current_us} 小于上次记录时间 {previous_us}"
                )
            }
            Self::RemoteClockRollback { recv_us, send_us } => {
                write!(
                    f,
                    "检测到远端节点时钟回退：远端发送时间 {send_us} 小于远端接收时间 {recv_us}"
                )
            }
            Self::InvalidPeerId { reason } => {
                write!(f, "无效的对等节点标识：{reason}")
            }
            Self::InvalidSessionId { reason } => {
                write!(f, "无效的共享会话标识：{reason}")
            }
            Self::RttExceeded { rtt_us, max_rtt_us } => {
                write!(
                    f,
                    "往返时延超限：实测往返时延 {rtt_us} 微秒超过允许上限 {max_rtt_us} 微秒"
                )
            }
            Self::RttJitterExceeded {
                jitter_us,
                max_jitter_us,
            } => {
                write!(
                    f,
                    "往返时延抖动超限：当前抖动 {jitter_us:.2} 微秒超过允许阈值 {max_jitter_us:.2} 微秒"
                )
            }
            Self::InvalidConfig { reason } => {
                write!(f, "非法同步配置参数：{reason}")
            }
            Self::ForceBeatDeniedWithPeers { active_peers } => {
                write!(
                    f,
                    "拒绝强制重设相位原点：当前共享会话存在 {active_peers} 个活跃对等节点，单节点模式不允许覆盖他方相位"
                )
            }
            Self::UnknownPeer { peer_id } => {
                write!(f, "未找到指定的对等节点：{peer_id}")
            }
            Self::MissingClockOffset { peer_id } => {
                write!(f, "对等节点 {peer_id} 尚未建立有效的时钟偏移估计")
            }
        }
    }
}

impl std::error::Error for LinkSyncError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PeerId(String);

impl PeerId {
    pub fn new(raw: impl Into<String>) -> Result<Self, LinkSyncError> {
        let value = raw.into();
        validate_identifier(&value, true)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SessionId(String);

impl SessionId {
    pub fn new(raw: impl Into<String>) -> Result<Self, LinkSyncError> {
        let value = raw.into();
        validate_identifier(&value, false)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn validate_identifier(value: &str, is_peer: bool) -> Result<(), LinkSyncError> {
    let reason = if value.is_empty() {
        Some("标识不能为空")
    } else if value.len() > MAX_IDENTIFIER_LEN {
        Some("标识长度不能超过 64 个字符")
    } else if value.bytes().any(|b| !b.is_ascii_graphic()) {
        Some("标识仅允许包含可见基本字符且不能包含空白字符")
    } else {
        None
    };

    if let Some(msg) = reason {
        if is_peer {
            Err(LinkSyncError::InvalidPeerId { reason: msg })
        } else {
            Err(LinkSyncError::InvalidSessionId { reason: msg })
        }
    } else {
        Ok(())
    }
}

pub fn validate_tempo_bpm(tempo_bpm: f64) -> Result<(), LinkSyncError> {
    if !tempo_bpm.is_finite() || tempo_bpm <= 0.0 || tempo_bpm > MAX_TEMPO_BPM {
        return Err(LinkSyncError::InvalidTempo { bpm: tempo_bpm });
    }
    Ok(())
}

pub fn validate_quantum(quantum: f64) -> Result<(), LinkSyncError> {
    if !quantum.is_finite() || quantum <= 0.0 {
        return Err(LinkSyncError::InvalidQuantum { quantum });
    }
    Ok(())
}

pub fn validate_beat(beat: f64) -> Result<(), LinkSyncError> {
    if !beat.is_finite() {
        return Err(LinkSyncError::InvalidBeat { beat });
    }
    Ok(())
}

pub fn default_quantum() -> f64 {
    DEFAULT_QUANTUM
}

pub fn max_tempo_bpm() -> f64 {
    MAX_TEMPO_BPM
}

pub fn phase_at_beat(beat: f64, quantum: f64) -> Result<f64, LinkSyncError> {
    validate_beat(beat)?;
    validate_quantum(quantum)?;
    let raw = beat.rem_euclid(quantum);
    if !raw.is_finite() {
        return Err(LinkSyncError::InvalidBeat { beat });
    }
    if raw >= quantum || raw == 0.0 {
        Ok(0.0)
    } else {
        Ok(raw)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SharedSessionTimeline {
    beat_origin: f64,
    time_origin_us: i64,
    tempo_bpm: f64,
    generation: u64,
}

impl SharedSessionTimeline {
    pub fn new(
        beat_origin: f64,
        time_origin_us: i64,
        tempo_bpm: f64,
        generation: u64,
    ) -> Result<Self, LinkSyncError> {
        validate_beat(beat_origin)?;
        validate_tempo_bpm(tempo_bpm)?;
        Ok(Self {
            beat_origin,
            time_origin_us,
            tempo_bpm,
            generation,
        })
    }

    pub fn beat_origin(&self) -> f64 {
        self.beat_origin
    }

    pub fn time_origin_us(&self) -> i64 {
        self.time_origin_us
    }

    pub fn tempo_bpm(&self) -> f64 {
        self.tempo_bpm
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn micros_per_beat(&self) -> f64 {
        MICROS_PER_MINUTE / self.tempo_bpm
    }

    pub fn beat_at_time(&self, time_us: i64) -> f64 {
        let delta_us = (time_us as i128 - self.time_origin_us as i128) as f64;
        self.beat_origin + delta_us * (self.tempo_bpm / MICROS_PER_MINUTE)
    }

    pub fn time_at_beat(&self, beat: f64) -> Result<i64, LinkSyncError> {
        validate_beat(beat)?;
        let delta_beats = beat - self.beat_origin;
        let delta_us = delta_beats * self.micros_per_beat();
        let target_us = (self.time_origin_us as f64) + delta_us;
        if !target_us.is_finite() || target_us < (i64::MIN as f64) || target_us > (i64::MAX as f64)
        {
            return Err(LinkSyncError::TimeOutOfRange { beat });
        }
        Ok(target_us.round() as i64)
    }

    pub fn phase_at_time(&self, time_us: i64, quantum: f64) -> Result<f64, LinkSyncError> {
        validate_quantum(quantum)?;
        let beat = self.beat_at_time(time_us);
        phase_at_beat(beat, quantum)
    }

    pub fn with_tempo_at_time(
        &self,
        new_tempo_bpm: f64,
        at_time_us: i64,
    ) -> Result<Self, LinkSyncError> {
        validate_tempo_bpm(new_tempo_bpm)?;
        let anchor_beat = self.beat_at_time(at_time_us);
        validate_beat(anchor_beat)?;
        Ok(Self {
            beat_origin: anchor_beat,
            time_origin_us: at_time_us,
            tempo_bpm: new_tempo_bpm,
            generation: self.generation.saturating_add(1),
        })
    }

    pub fn request_beat_at_time(
        &self,
        target_beat: f64,
        time_us: i64,
        quantum: f64,
    ) -> Result<(Self, BeatMappingOutcome), LinkSyncError> {
        validate_beat(target_beat)?;
        validate_quantum(quantum)?;
        let current_beat = self.beat_at_time(time_us);
        let shift_steps = ((target_beat - current_beat) / quantum).round();
        if !shift_steps.is_finite()
            || shift_steps < (i64::MIN as f64)
            || shift_steps > (i64::MAX as f64)
        {
            return Err(LinkSyncError::InvalidBeat { beat: target_beat });
        }
        let quantum_shift_count = shift_steps as i64;
        let beat_delta = (quantum_shift_count as f64) * quantum;
        let mapped_beat = current_beat + beat_delta;
        let updated = Self {
            beat_origin: self.beat_origin + beat_delta,
            time_origin_us: self.time_origin_us,
            tempo_bpm: self.tempo_bpm,
            generation: self.generation,
        };
        let preserved_phase = updated.phase_at_time(time_us, quantum)?;
        let outcome = BeatMappingOutcome {
            requested_beat: target_beat,
            mapped_beat,
            quantum_shift_count,
            preserved_phase,
            generation: updated.generation,
            broadcast_required: false,
        };
        Ok((updated, outcome))
    }

    pub fn force_beat_at_time(
        &self,
        target_beat: f64,
        time_us: i64,
        quantum: f64,
    ) -> Result<(Self, BeatMappingOutcome), LinkSyncError> {
        validate_beat(target_beat)?;
        validate_quantum(quantum)?;
        let updated = Self {
            beat_origin: target_beat,
            time_origin_us: time_us,
            tempo_bpm: self.tempo_bpm,
            generation: self.generation.saturating_add(1),
        };
        let preserved_phase = updated.phase_at_time(time_us, quantum)?;
        let outcome = BeatMappingOutcome {
            requested_beat: target_beat,
            mapped_beat: target_beat,
            quantum_shift_count: 0,
            preserved_phase,
            generation: updated.generation,
            broadcast_required: true,
        };
        Ok((updated, outcome))
    }

    pub fn next_quantum_boundary_beat(
        &self,
        time_us: i64,
        quantum: f64,
    ) -> Result<f64, LinkSyncError> {
        validate_quantum(quantum)?;
        let current_beat = self.beat_at_time(time_us);
        let phase = phase_at_beat(current_beat, quantum)?;
        if phase <= PHASE_BOUNDARY_EPSILON || (quantum - phase) <= PHASE_BOUNDARY_EPSILON {
            Ok((current_beat / quantum).round() * quantum)
        } else {
            Ok(current_beat + (quantum - phase))
        }
    }

    pub fn next_quantum_boundary_time_us(
        &self,
        time_us: i64,
        quantum: f64,
    ) -> Result<i64, LinkSyncError> {
        let next_beat = self.next_quantum_boundary_beat(time_us, quantum)?;
        let candidate_time = self.time_at_beat(next_beat)?;
        if candidate_time < time_us {
            let following_beat = next_beat + quantum;
            self.time_at_beat(following_beat)
        } else {
            Ok(candidate_time)
        }
    }

    pub fn shifted_by_clock_offset(&self, offset_us: i64) -> Self {
        Self {
            beat_origin: self.beat_origin,
            time_origin_us: self.time_origin_us.saturating_sub(offset_us),
            tempo_bpm: self.tempo_bpm,
            generation: self.generation,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatMappingOutcome {
    pub requested_beat: f64,
    pub mapped_beat: f64,
    pub quantum_shift_count: i64,
    pub preserved_phase: f64,
    pub generation: u64,
    pub broadcast_required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForceBeatMode {
    SingleNodeOnly,
    ExplicitHostOverride,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockPingPongSample {
    pub t1_local_send_us: u64,
    pub t2_remote_recv_us: i64,
    pub t3_remote_send_us: i64,
    pub t4_local_recv_us: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilteredClockSample {
    pub rtt_us: u64,
    pub offset_us: i64,
    pub observed_at_local_us: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockOffsetFilter {
    window_size: usize,
    max_rtt_us: u64,
    max_rtt_jitter_us: f64,
    samples: VecDeque<FilteredClockSample>,
}

impl ClockOffsetFilter {
    pub fn new(
        window_size: usize,
        max_rtt_us: u64,
        max_rtt_jitter_us: f64,
    ) -> Result<Self, LinkSyncError> {
        if window_size == 0 {
            return Err(LinkSyncError::InvalidConfig {
                reason: "时钟滤波窗口容量必须大于 0",
            });
        }
        if max_rtt_us == 0 {
            return Err(LinkSyncError::InvalidConfig {
                reason: "最大允许往返时延必须大于 0 微秒",
            });
        }
        if !max_rtt_jitter_us.is_finite() || max_rtt_jitter_us <= 0.0 {
            return Err(LinkSyncError::InvalidConfig {
                reason: "最大允许往返时延抖动阈值必须为大于 0 的有限实数",
            });
        }
        Ok(Self {
            window_size,
            max_rtt_us,
            max_rtt_jitter_us,
            samples: VecDeque::new(),
        })
    }

    pub fn push_sample(
        &mut self,
        sample: ClockPingPongSample,
    ) -> Result<FilteredClockSample, LinkSyncError> {
        if sample.t4_local_recv_us < sample.t1_local_send_us {
            return Err(LinkSyncError::ClockRollback {
                previous_us: sample.t1_local_send_us,
                current_us: sample.t4_local_recv_us,
            });
        }
        if sample.t3_remote_send_us < sample.t2_remote_recv_us {
            return Err(LinkSyncError::RemoteClockRollback {
                recv_us: sample.t2_remote_recv_us,
                send_us: sample.t3_remote_send_us,
            });
        }

        let local_elapsed = (sample.t4_local_recv_us as i128) - (sample.t1_local_send_us as i128);
        let remote_dwell = (sample.t3_remote_send_us as i128) - (sample.t2_remote_recv_us as i128);
        let rtt_i128 = (local_elapsed - remote_dwell).max(0);
        let rtt_us = if rtt_i128 > (u64::MAX as i128) {
            u64::MAX
        } else {
            rtt_i128 as u64
        };
        if rtt_us > self.max_rtt_us {
            return Err(LinkSyncError::RttExceeded {
                rtt_us,
                max_rtt_us: self.max_rtt_us,
            });
        }

        let offset_i128 = ((sample.t2_remote_recv_us as i128 - sample.t1_local_send_us as i128)
            + (sample.t3_remote_send_us as i128 - sample.t4_local_recv_us as i128))
            / 2;
        let offset_us = offset_i128.clamp(i64::MIN as i128, i64::MAX as i128) as i64;

        let entry = FilteredClockSample {
            rtt_us,
            offset_us,
            observed_at_local_us: sample.t4_local_recv_us,
        };

        let mut candidate_rtts: Vec<f64> = self.samples.iter().map(|s| s.rtt_us as f64).collect();
        if candidate_rtts.len() >= self.window_size {
            candidate_rtts.remove(0);
        }
        candidate_rtts.push(entry.rtt_us as f64);
        let candidate_jitter = compute_variance(&candidate_rtts).sqrt();
        if candidate_jitter > self.max_rtt_jitter_us {
            return Err(LinkSyncError::RttJitterExceeded {
                jitter_us: candidate_jitter,
                max_jitter_us: self.max_rtt_jitter_us,
            });
        }

        if self.samples.len() >= self.window_size {
            self.samples.pop_front();
        }
        self.samples.push_back(entry);
        Ok(entry)
    }

    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }

    pub fn median_offset_us(&self) -> Option<i64> {
        if self.samples.is_empty() {
            return None;
        }
        let mut offsets: Vec<i64> = self.samples.iter().map(|s| s.offset_us).collect();
        offsets.sort_unstable();
        let mid = offsets.len() / 2;
        if offsets.len() % 2 == 1 {
            Some(offsets[mid])
        } else {
            let sum = (offsets[mid - 1] as i128) + (offsets[mid] as i128);
            Some((sum / 2) as i64)
        }
    }

    pub fn rtt_variance_us2(&self) -> Option<f64> {
        if self.samples.is_empty() {
            return None;
        }
        let rtts: Vec<f64> = self.samples.iter().map(|s| s.rtt_us as f64).collect();
        Some(compute_variance(&rtts))
    }

    pub fn rtt_jitter_us(&self) -> Option<f64> {
        self.rtt_variance_us2().map(f64::sqrt)
    }

    pub fn local_to_remote_time_us(&self, local_us: u64) -> Option<i64> {
        let offset = self.median_offset_us()?;
        let projected = (local_us as i128) + (offset as i128);
        Some(projected.clamp(i64::MIN as i128, i64::MAX as i128) as i64)
    }

    pub fn remote_to_local_time_us(&self, remote_us: i64) -> Option<i64> {
        let offset = self.median_offset_us()?;
        let projected = (remote_us as i128) - (offset as i128);
        Some(projected.clamp(i64::MIN as i128, i64::MAX as i128) as i64)
    }
}

fn compute_variance(values: &[f64]) -> f64 {
    if values.len() <= 1 {
        return 0.0;
    }
    let count = values.len() as f64;
    let mean = values.iter().sum::<f64>() / count;
    let sum_sq = values
        .iter()
        .map(|v| {
            let diff = *v - mean;
            diff * diff
        })
        .sum::<f64>();
    sum_sq / count
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportSyncState {
    pub is_playing: bool,
    pub transport_change_time_us: i64,
    pub transport_generation: u64,
    pub origin_peer_id: PeerId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeerAnnouncement {
    pub peer_id: PeerId,
    pub session_id: SessionId,
    pub session_node_count: usize,
    pub timeline: SharedSessionTimeline,
    pub transport: Option<TransportSyncState>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeerRecord {
    pub peer_id: PeerId,
    pub session_id: SessionId,
    pub session_node_count: usize,
    pub timeline: SharedSessionTimeline,
    pub transport: Option<TransportSyncState>,
    pub last_seen_local_us: u64,
    pub clock_filter: ClockOffsetFilter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionMergeDecision {
    KeptLocal,
    AdoptedRemote,
    UpdatedSameSession,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportIngestOutcome {
    Applied,
    IgnoredDisabled,
    IgnoredLoopback,
    IgnoredStale,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizedStartPlan {
    pub launch_time_us: i64,
    pub beat_mapping: BeatMappingOutcome,
    pub transport_state: TransportSyncState,
    pub broadcast_transport: Option<TransportSyncState>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkSyncConfig {
    pub clock_window_size: usize,
    pub max_rtt_us: u64,
    pub max_rtt_jitter_us: f64,
    pub peer_ttl_us: u64,
    pub start_stop_sync_enabled: bool,
}

impl Default for LinkSyncConfig {
    fn default() -> Self {
        Self {
            clock_window_size: DEFAULT_CLOCK_WINDOW_SIZE,
            max_rtt_us: DEFAULT_MAX_RTT_US,
            max_rtt_jitter_us: DEFAULT_MAX_RTT_JITTER_US,
            peer_ttl_us: DEFAULT_PEER_TTL_US,
            start_stop_sync_enabled: false,
        }
    }
}

impl LinkSyncConfig {
    pub fn validate(&self) -> Result<(), LinkSyncError> {
        let _ = ClockOffsetFilter::new(
            self.clock_window_size,
            self.max_rtt_us,
            self.max_rtt_jitter_us,
        )?;
        if self.peer_ttl_us == 0 {
            return Err(LinkSyncError::InvalidConfig {
                reason: "对等节点离线超时时间必须大于 0 微秒",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkSessionEngine {
    local_peer_id: PeerId,
    session_id: SessionId,
    timeline: SharedSessionTimeline,
    transport: TransportSyncState,
    config: LinkSyncConfig,
    last_local_clock_us: u64,
    peers: BTreeMap<PeerId, PeerRecord>,
}

impl LinkSessionEngine {
    pub fn new(
        local_peer_id: PeerId,
        session_id: SessionId,
        initial_tempo_bpm: f64,
        initial_local_time_us: u64,
        config: LinkSyncConfig,
    ) -> Result<Self, LinkSyncError> {
        config.validate()?;
        let timeline = SharedSessionTimeline::new(
            0.0,
            initial_local_time_us.min(i64::MAX as u64) as i64,
            initial_tempo_bpm,
            1,
        )?;
        let transport = TransportSyncState {
            is_playing: false,
            transport_change_time_us: initial_local_time_us.min(i64::MAX as u64) as i64,
            transport_generation: 0,
            origin_peer_id: local_peer_id.clone(),
        };
        Ok(Self {
            local_peer_id,
            session_id,
            timeline,
            transport,
            config,
            last_local_clock_us: initial_local_time_us,
            peers: BTreeMap::new(),
        })
    }

    pub fn local_peer_id(&self) -> &PeerId {
        &self.local_peer_id
    }

    pub fn session_id(&self) -> &SessionId {
        &self.session_id
    }

    pub fn timeline(&self) -> SharedSessionTimeline {
        self.timeline
    }

    pub fn transport(&self) -> &TransportSyncState {
        &self.transport
    }

    pub fn start_stop_sync_enabled(&self) -> bool {
        self.config.start_stop_sync_enabled
    }

    pub fn set_start_stop_sync_enabled(&mut self, enabled: bool) {
        self.config.start_stop_sync_enabled = enabled;
    }

    pub fn active_peer_count(&self) -> usize {
        self.peers.len()
    }

    pub fn session_node_count(&self) -> usize {
        let same_session_peers = self
            .peers
            .values()
            .filter(|peer| peer.session_id == self.session_id)
            .count();
        1 + same_session_peers
    }

    pub fn peer_ids(&self) -> BTreeSet<PeerId> {
        self.peers.keys().cloned().collect()
    }

    pub fn peer_record(&self, peer_id: &PeerId) -> Option<&PeerRecord> {
        self.peers.get(peer_id)
    }

    pub fn advance_local_clock(&mut self, now_local_us: u64) -> Result<(), LinkSyncError> {
        if now_local_us < self.last_local_clock_us {
            return Err(LinkSyncError::ClockRollback {
                previous_us: self.last_local_clock_us,
                current_us: now_local_us,
            });
        }
        self.last_local_clock_us = now_local_us;
        Ok(())
    }

    pub fn beat_at_local_time(&self, local_time_us: u64) -> f64 {
        self.timeline
            .beat_at_time(local_time_us.min(i64::MAX as u64) as i64)
    }

    pub fn phase_at_local_time(
        &self,
        local_time_us: u64,
        quantum: f64,
    ) -> Result<f64, LinkSyncError> {
        self.timeline
            .phase_at_time(local_time_us.min(i64::MAX as u64) as i64, quantum)
    }

    pub fn set_tempo_at_time(
        &mut self,
        new_tempo_bpm: f64,
        now_local_us: u64,
    ) -> Result<SharedSessionTimeline, LinkSyncError> {
        self.advance_local_clock(now_local_us)?;
        let updated = self
            .timeline
            .with_tempo_at_time(new_tempo_bpm, now_local_us.min(i64::MAX as u64) as i64)?;
        self.timeline = updated;
        Ok(updated)
    }

    pub fn request_beat_at_time(
        &mut self,
        target_beat: f64,
        at_local_time_us: u64,
        quantum: f64,
    ) -> Result<BeatMappingOutcome, LinkSyncError> {
        let (updated, outcome) = self.timeline.request_beat_at_time(
            target_beat,
            at_local_time_us.min(i64::MAX as u64) as i64,
            quantum,
        )?;
        self.timeline = updated;
        Ok(outcome)
    }

    pub fn force_beat_at_time(
        &mut self,
        target_beat: f64,
        at_local_time_us: u64,
        quantum: f64,
        mode: ForceBeatMode,
    ) -> Result<BeatMappingOutcome, LinkSyncError> {
        if mode == ForceBeatMode::SingleNodeOnly && !self.peers.is_empty() {
            return Err(LinkSyncError::ForceBeatDeniedWithPeers {
                active_peers: self.peers.len(),
            });
        }
        let (updated, outcome) = self.timeline.force_beat_at_time(
            target_beat,
            at_local_time_us.min(i64::MAX as u64) as i64,
            quantum,
        )?;
        self.timeline = updated;
        Ok(outcome)
    }

    pub fn record_peer_ping_pong(
        &mut self,
        peer_id: &PeerId,
        sample: ClockPingPongSample,
    ) -> Result<FilteredClockSample, LinkSyncError> {
        self.advance_local_clock(sample.t4_local_recv_us)?;
        let Some(peer) = self.peers.get_mut(peer_id) else {
            return Err(LinkSyncError::UnknownPeer {
                peer_id: peer_id.as_str().to_string(),
            });
        };
        let filtered = peer.clock_filter.push_sample(sample)?;
        peer.last_seen_local_us = sample.t4_local_recv_us;
        Ok(filtered)
    }

    pub fn peer_median_offset_us(&self, peer_id: &PeerId) -> Result<i64, LinkSyncError> {
        let Some(peer) = self.peers.get(peer_id) else {
            return Err(LinkSyncError::UnknownPeer {
                peer_id: peer_id.as_str().to_string(),
            });
        };
        peer.clock_filter
            .median_offset_us()
            .ok_or_else(|| LinkSyncError::MissingClockOffset {
                peer_id: peer_id.as_str().to_string(),
            })
    }

    pub fn ingest_peer_announcement(
        &mut self,
        announcement: PeerAnnouncement,
        now_local_us: u64,
    ) -> Result<SessionMergeDecision, LinkSyncError> {
        self.advance_local_clock(now_local_us)?;
        if announcement.peer_id == self.local_peer_id {
            return Ok(SessionMergeDecision::KeptLocal);
        }

        let clock_window = self.config.clock_window_size;
        let max_rtt = self.config.max_rtt_us;
        let max_jitter = self.config.max_rtt_jitter_us;
        let existing_filter = self
            .peers
            .get(&announcement.peer_id)
            .map(|p| p.clock_filter.clone());
        let clock_filter = match existing_filter {
            Some(filter) => filter,
            None => ClockOffsetFilter::new(clock_window, max_rtt, max_jitter)?,
        };
        let median_offset = clock_filter.median_offset_us().unwrap_or(0);

        let record = PeerRecord {
            peer_id: announcement.peer_id.clone(),
            session_id: announcement.session_id.clone(),
            session_node_count: announcement.session_node_count.max(1),
            timeline: announcement.timeline,
            transport: announcement.transport.clone(),
            last_seen_local_us: now_local_us,
            clock_filter,
        };
        self.peers.insert(announcement.peer_id.clone(), record);

        let decision = self.arbitrate_session_merge(
            &announcement.session_id,
            announcement.session_node_count.max(1),
            announcement.timeline,
            median_offset,
        );

        if let Some(remote_transport) = announcement.transport {
            let _ = self.apply_remote_transport(&remote_transport, median_offset);
        }

        Ok(decision)
    }

    fn arbitrate_session_merge(
        &mut self,
        remote_session_id: &SessionId,
        remote_node_count: usize,
        remote_timeline: SharedSessionTimeline,
        median_offset_us: i64,
    ) -> SessionMergeDecision {
        let local_count = self.session_node_count();
        let translated_timeline = remote_timeline.shifted_by_clock_offset(median_offset_us);

        if *remote_session_id == self.session_id {
            if translated_timeline.generation() > self.timeline.generation() {
                self.timeline = translated_timeline;
                return SessionMergeDecision::UpdatedSameSession;
            }
            return SessionMergeDecision::KeptLocal;
        }

        let remote_wins = if remote_node_count != local_count {
            remote_node_count > local_count
        } else {
            *remote_session_id < self.session_id
        };

        if remote_wins {
            self.session_id = remote_session_id.clone();
            self.timeline = translated_timeline;
            SessionMergeDecision::AdoptedRemote
        } else {
            SessionMergeDecision::KeptLocal
        }
    }

    pub fn evict_expired_peers(&mut self, now_local_us: u64) -> Result<Vec<PeerId>, LinkSyncError> {
        self.advance_local_clock(now_local_us)?;
        let ttl = self.config.peer_ttl_us;
        let expired: Vec<PeerId> = self
            .peers
            .iter()
            .filter_map(|(id, record)| {
                if now_local_us.saturating_sub(record.last_seen_local_us) > ttl {
                    Some(id.clone())
                } else {
                    None
                }
            })
            .collect();
        for peer_id in &expired {
            self.peers.remove(peer_id);
        }
        Ok(expired)
    }

    pub fn set_is_playing(
        &mut self,
        is_playing: bool,
        at_local_time_us: u64,
    ) -> Result<Option<TransportSyncState>, LinkSyncError> {
        self.advance_local_clock(at_local_time_us)?;
        let next_generation = self.transport.transport_generation.saturating_add(1);
        let updated = TransportSyncState {
            is_playing,
            transport_change_time_us: at_local_time_us.min(i64::MAX as u64) as i64,
            transport_generation: next_generation,
            origin_peer_id: self.local_peer_id.clone(),
        };
        self.transport = updated.clone();
        if self.config.start_stop_sync_enabled {
            Ok(Some(updated))
        } else {
            Ok(None)
        }
    }

    pub fn request_beat_at_start_playing_time(
        &mut self,
        target_beat: f64,
        now_local_us: u64,
        quantum: f64,
    ) -> Result<QuantizedStartPlan, LinkSyncError> {
        self.advance_local_clock(now_local_us)?;
        validate_beat(target_beat)?;
        validate_quantum(quantum)?;
        let now_i64 = now_local_us.min(i64::MAX as u64) as i64;
        let launch_time_us = self
            .timeline
            .next_quantum_boundary_time_us(now_i64, quantum)?;
        let (updated_timeline, beat_mapping) =
            self.timeline
                .request_beat_at_time(target_beat, launch_time_us, quantum)?;
        self.timeline = updated_timeline;

        let next_generation = self.transport.transport_generation.saturating_add(1);
        let transport_state = TransportSyncState {
            is_playing: true,
            transport_change_time_us: launch_time_us,
            transport_generation: next_generation,
            origin_peer_id: self.local_peer_id.clone(),
        };
        self.transport = transport_state.clone();
        let broadcast_transport = if self.config.start_stop_sync_enabled {
            Some(transport_state.clone())
        } else {
            None
        };

        Ok(QuantizedStartPlan {
            launch_time_us,
            beat_mapping,
            transport_state,
            broadcast_transport,
        })
    }

    pub fn ingest_remote_transport(
        &mut self,
        remote_state: &TransportSyncState,
        sender_peer_id: &PeerId,
        now_local_us: u64,
    ) -> Result<TransportIngestOutcome, LinkSyncError> {
        self.advance_local_clock(now_local_us)?;
        let offset_us = self
            .peers
            .get(sender_peer_id)
            .and_then(|peer| peer.clock_filter.median_offset_us())
            .unwrap_or(0);
        Ok(self.apply_remote_transport(remote_state, offset_us))
    }

    fn apply_remote_transport(
        &mut self,
        remote_state: &TransportSyncState,
        offset_us: i64,
    ) -> TransportIngestOutcome {
        if !self.config.start_stop_sync_enabled {
            return TransportIngestOutcome::IgnoredDisabled;
        }
        if remote_state.origin_peer_id == self.local_peer_id {
            return TransportIngestOutcome::IgnoredLoopback;
        }
        let translated_time = remote_state
            .transport_change_time_us
            .saturating_sub(offset_us);
        let is_newer = if remote_state.transport_generation != self.transport.transport_generation {
            remote_state.transport_generation > self.transport.transport_generation
        } else {
            translated_time > self.transport.transport_change_time_us
        };
        if !is_newer {
            return TransportIngestOutcome::IgnoredStale;
        }

        self.transport = TransportSyncState {
            is_playing: remote_state.is_playing,
            transport_change_time_us: translated_time,
            transport_generation: remote_state.transport_generation,
            origin_peer_id: remote_state.origin_peer_id.clone(),
        };
        TransportIngestOutcome::Applied
    }
}

#[cfg(test)]
mod tests;
