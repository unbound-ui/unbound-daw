use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkSyncError {
    InvalidPeerId,
    InvalidSessionId,
    InvalidTempoBpm,
    InvalidQuantumBeats,
    InvalidTimestampUs,
    InvalidBeatPosition,
    InvalidPhaseOffset,
    InvalidClockDriftPpm,
    InvalidLatencyCompensation,
    ClockWentBackwards,
    PeerNotFound,
    PeerLimitExceeded,
    PeerAlreadyRegistered,
    SessionMismatch,
    StaleTimelineEpoch,
    StartStopSyncDisabled,
    EmptySession,
    InvalidConfig,
    SnapshotCorrupted,
}

impl fmt::Display for LinkSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidPeerId => "节点标识不能为空或超出长度上限",
            Self::InvalidSessionId => "会话标识不能为空或超出长度上限",
            Self::InvalidTempoBpm => "速度值必须为有限数值且位于允许的 BPM 范围内",
            Self::InvalidQuantumBeats => "量子拍数必须为有限正数且位于允许范围内",
            Self::InvalidTimestampUs => "时间戳必须为有效且未溢出的微秒值",
            Self::InvalidBeatPosition => "拍位必须为有限数值",
            Self::InvalidPhaseOffset => "相位偏移必须为有限数值且未超出量子范围",
            Self::InvalidClockDriftPpm => "时钟漂移率必须为有限数值且位于允许范围内",
            Self::InvalidLatencyCompensation => "延迟补偿值超出允许的微秒范围",
            Self::ClockWentBackwards => "本地单调时钟不得回退",
            Self::PeerNotFound => "未找到指定的 Link 节点",
            Self::PeerLimitExceeded => "会话节点数量已达到协议上限",
            Self::PeerAlreadyRegistered => "节点标识已存在于当前会话",
            Self::SessionMismatch => "节点的会话标识与当前会话不匹配",
            Self::StaleTimelineEpoch => "远端时间线代次已过期，拒绝覆盖当前状态",
            Self::StartStopSyncDisabled => "当前会话未启用启停同步协议",
            Self::EmptySession => "当前会话没有活跃节点",
            Self::InvalidConfig => "会话协议配置参数不合法",
            Self::SnapshotCorrupted => "会话快照校验失败，存在不一致字段",
        };
        f.write_str(msg)
    }
}

impl Error for LinkSyncError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkTransportState {
    Stopped,
    ArmedStart,
    Playing,
    ArmedStop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkConflictPolicy {
    LatestEpochWins,
    HighestRevisionWins,
    MasterTempoPriority,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkProtocolConfig {
    pub min_tempo_bpm: f64,
    pub max_tempo_bpm: f64,
    pub min_quantum_beats: f64,
    pub max_quantum_beats: f64,
    pub peer_timeout_us: u64,
    pub max_peers: usize,
    pub max_clock_drift_ppm: f64,
    pub max_latency_comp_us: i64,
    pub phase_lock_tolerance_beats: f64,
    pub start_stop_sync_enabled: bool,
    pub conflict_policy: LinkConflictPolicy,
}

impl LinkProtocolConfig {
    pub fn standard() -> Self {
        Self {
            min_tempo_bpm: 20.0,
            max_tempo_bpm: 999.0,
            min_quantum_beats: 1.0,
            max_quantum_beats: 64.0,
            peer_timeout_us: 5_000_000,
            max_peers: 64,
            max_clock_drift_ppm: 500.0,
            max_latency_comp_us: 250_000,
            phase_lock_tolerance_beats: 0.005,
            start_stop_sync_enabled: true,
            conflict_policy: LinkConflictPolicy::LatestEpochWins,
        }
    }

    pub fn validate(&self) -> Result<(), LinkSyncError> {
        if !self.min_tempo_bpm.is_finite()
            || !self.max_tempo_bpm.is_finite()
            || self.min_tempo_bpm <= 0.0
            || self.max_tempo_bpm < self.min_tempo_bpm
        {
            return Err(LinkSyncError::InvalidConfig);
        }
        if !self.min_quantum_beats.is_finite()
            || !self.max_quantum_beats.is_finite()
            || self.min_quantum_beats <= 0.0
            || self.max_quantum_beats < self.min_quantum_beats
        {
            return Err(LinkSyncError::InvalidConfig);
        }
        if self.peer_timeout_us == 0 || self.max_peers == 0 {
            return Err(LinkSyncError::InvalidConfig);
        }
        if !self.max_clock_drift_ppm.is_finite() || self.max_clock_drift_ppm <= 0.0 {
            return Err(LinkSyncError::InvalidConfig);
        }
        if self.max_latency_comp_us < 0 {
            return Err(LinkSyncError::InvalidConfig);
        }
        if !self.phase_lock_tolerance_beats.is_finite()
            || self.phase_lock_tolerance_beats < 0.0
            || self.phase_lock_tolerance_beats >= 1.0
        {
            return Err(LinkSyncError::InvalidConfig);
        }
        Ok(())
    }
}

fn validate_identifier(value: &str, err: LinkSyncError) -> Result<(), LinkSyncError> {
    if value.is_empty() || value.len() > 64 || value.trim().is_empty() {
        return Err(err);
    }
    Ok(())
}

fn validate_tempo(bpm: f64, config: &LinkProtocolConfig) -> Result<(), LinkSyncError> {
    if !bpm.is_finite() || bpm < config.min_tempo_bpm || bpm > config.max_tempo_bpm {
        return Err(LinkSyncError::InvalidTempoBpm);
    }
    Ok(())
}

fn validate_quantum(quantum_beats: f64, config: &LinkProtocolConfig) -> Result<(), LinkSyncError> {
    if !quantum_beats.is_finite()
        || quantum_beats < config.min_quantum_beats
        || quantum_beats > config.max_quantum_beats
    {
        return Err(LinkSyncError::InvalidQuantumBeats);
    }
    Ok(())
}

fn positive_mod(value: f64, modulus: f64) -> f64 {
    let rem = value.rem_euclid(modulus);
    if rem >= modulus || !rem.is_finite() {
        0.0
    } else {
        rem
    }
}

fn shortest_phase_delta(phase_a: f64, phase_b: f64, quantum_beats: f64) -> f64 {
    let diff = positive_mod(phase_a - phase_b, quantum_beats);
    let half = quantum_beats * 0.5;
    if diff > half {
        diff - quantum_beats
    } else {
        diff
    }
}

fn mix_fnv1a(hash: u64, bytes: &[u8]) -> u64 {
    let mut acc = hash;
    for byte in bytes {
        acc ^= u64::from(*byte);
        acc = acc.wrapping_mul(1_099_511_628_211);
    }
    acc
}

fn compute_snapshot_checksum(
    session_id: &str,
    timeline: &LinkTimeline,
    peers: &BTreeMap<String, LinkPeerState>,
    is_playing: bool,
    transport_state: LinkTransportState,
    last_command_epoch: u64,
    last_time_us: u64,
) -> u64 {
    let mut hash = 14_695_981_039_346_656_037_u64;
    hash = mix_fnv1a(hash, session_id.as_bytes());
    hash = mix_fnv1a(hash, &timeline.tempo_bpm.to_bits().to_le_bytes());
    hash = mix_fnv1a(hash, &timeline.beat_origin.to_bits().to_le_bytes());
    hash = mix_fnv1a(hash, &timeline.time_origin_us.to_le_bytes());
    hash = mix_fnv1a(hash, &timeline.quantum_beats.to_bits().to_le_bytes());
    hash = mix_fnv1a(hash, &timeline.epoch.to_le_bytes());
    hash = mix_fnv1a(hash, &timeline.revision.to_le_bytes());
    hash = mix_fnv1a(hash, &[u8::from(is_playing)]);
    let state_tag = match transport_state {
        LinkTransportState::Stopped => 0_u8,
        LinkTransportState::ArmedStart => 1_u8,
        LinkTransportState::Playing => 2_u8,
        LinkTransportState::ArmedStop => 3_u8,
    };
    hash = mix_fnv1a(hash, &[state_tag]);
    hash = mix_fnv1a(hash, &last_command_epoch.to_le_bytes());
    hash = mix_fnv1a(hash, &last_time_us.to_le_bytes());
    hash = mix_fnv1a(hash, &(peers.len() as u64).to_le_bytes());
    for (peer_id, peer) in peers {
        hash = mix_fnv1a(hash, peer_id.as_bytes());
        hash = mix_fnv1a(hash, &peer.last_seen_us.to_le_bytes());
        hash = mix_fnv1a(hash, &peer.estimated_offset_us.to_le_bytes());
        hash = mix_fnv1a(hash, &peer.latency_comp_us.to_le_bytes());
        hash = mix_fnv1a(hash, &peer.timeline_epoch.to_le_bytes());
        hash = mix_fnv1a(hash, &peer.timeline_revision.to_le_bytes());
    }
    hash
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkTimeline {
    pub tempo_bpm: f64,
    pub beat_origin: f64,
    pub time_origin_us: u64,
    pub quantum_beats: f64,
    pub epoch: u64,
    pub revision: u64,
}

impl LinkTimeline {
    pub fn new(
        tempo_bpm: f64,
        beat_origin: f64,
        time_origin_us: u64,
        quantum_beats: f64,
        config: &LinkProtocolConfig,
    ) -> Result<Self, LinkSyncError> {
        config.validate()?;
        validate_tempo(tempo_bpm, config)?;
        if !beat_origin.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition);
        }
        validate_quantum(quantum_beats, config)?;
        Ok(Self {
            tempo_bpm,
            beat_origin,
            time_origin_us,
            quantum_beats,
            epoch: 1,
            revision: 1,
        })
    }

    pub fn beat_at_time(&self, time_us: u64) -> Result<f64, LinkSyncError> {
        if !self.tempo_bpm.is_finite() || self.tempo_bpm <= 0.0 || !self.beat_origin.is_finite() {
            return Err(LinkSyncError::InvalidTempoBpm);
        }
        let delta_us = (time_us as f64) - (self.time_origin_us as f64);
        let beats_per_us = self.tempo_bpm / 60_000_000.0;
        let beat = self.beat_origin + delta_us * beats_per_us;
        if !beat.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition);
        }
        Ok(beat)
    }

    pub fn time_at_beat(&self, beat: f64) -> Result<u64, LinkSyncError> {
        if !beat.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition);
        }
        if !self.tempo_bpm.is_finite() || self.tempo_bpm <= 0.0 || !self.beat_origin.is_finite() {
            return Err(LinkSyncError::InvalidTempoBpm);
        }
        let us_per_beat = 60_000_000.0 / self.tempo_bpm;
        let target_us = (self.time_origin_us as f64) + (beat - self.beat_origin) * us_per_beat;
        if !target_us.is_finite() || target_us < 0.0 || target_us > (u64::MAX as f64) {
            return Err(LinkSyncError::InvalidTimestampUs);
        }
        Ok(target_us.round() as u64)
    }

    pub fn phase_at_time(&self, time_us: u64, quantum_beats: f64) -> Result<f64, LinkSyncError> {
        if !quantum_beats.is_finite() || quantum_beats <= 0.0 {
            return Err(LinkSyncError::InvalidQuantumBeats);
        }
        let beat = self.beat_at_time(time_us)?;
        Ok(positive_mod(beat, quantum_beats))
    }

    pub fn normalized_phase(&self, time_us: u64) -> Result<f64, LinkSyncError> {
        let phase = self.phase_at_time(time_us, self.quantum_beats)?;
        Ok(phase / self.quantum_beats)
    }

    pub fn next_quantum_boundary_beat(
        &self,
        current_beat: f64,
        quantum_beats: f64,
    ) -> Result<f64, LinkSyncError> {
        if !current_beat.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition);
        }
        if !quantum_beats.is_finite() || quantum_beats <= 0.0 {
            return Err(LinkSyncError::InvalidQuantumBeats);
        }
        let phase = positive_mod(current_beat, quantum_beats);
        if phase <= 1e-9 {
            Ok(current_beat)
        } else {
            Ok(current_beat + (quantum_beats - phase))
        }
    }

    pub fn next_quantum_boundary_time_us(
        &self,
        time_us: u64,
        quantum_beats: f64,
    ) -> Result<u64, LinkSyncError> {
        let beat = self.beat_at_time(time_us)?;
        let boundary_beat = self.next_quantum_boundary_beat(beat, quantum_beats)?;
        self.time_at_beat(boundary_beat)
    }

    pub fn request_beat_at_time(
        &mut self,
        target_beat: f64,
        time_us: u64,
        quantum_beats: f64,
        config: &LinkProtocolConfig,
    ) -> Result<f64, LinkSyncError> {
        if !target_beat.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition);
        }
        validate_quantum(quantum_beats, config)?;
        let current_beat = self.beat_at_time(time_us)?;
        let current_phase = positive_mod(current_beat, quantum_beats);
        let target_phase = positive_mod(target_beat, quantum_beats);
        let shift = shortest_phase_delta(target_phase, current_phase, quantum_beats);
        let new_beat = current_beat + shift;
        self.beat_origin = new_beat;
        self.time_origin_us = time_us;
        self.quantum_beats = quantum_beats;
        self.epoch = self.epoch.saturating_add(1);
        self.revision = self.revision.saturating_add(1);
        Ok(shift)
    }

    pub fn force_beat_at_time(
        &mut self,
        target_beat: f64,
        time_us: u64,
        config: &LinkProtocolConfig,
    ) -> Result<(), LinkSyncError> {
        config.validate()?;
        if !target_beat.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition);
        }
        self.beat_origin = target_beat;
        self.time_origin_us = time_us;
        self.epoch = self.epoch.saturating_add(1);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_tempo(
        &mut self,
        new_tempo_bpm: f64,
        at_time_us: u64,
        config: &LinkProtocolConfig,
    ) -> Result<(), LinkSyncError> {
        validate_tempo(new_tempo_bpm, config)?;
        let beat_now = self.beat_at_time(at_time_us)?;
        self.beat_origin = beat_now;
        self.time_origin_us = at_time_us;
        self.tempo_bpm = new_tempo_bpm;
        self.epoch = self.epoch.saturating_add(1);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkPeerState {
    pub peer_id: String,
    pub session_id: String,
    pub last_seen_us: u64,
    pub estimated_offset_us: i64,
    pub clock_drift_ppm: f64,
    pub latency_comp_us: i64,
    pub is_playing: bool,
    pub transport_state: LinkTransportState,
    pub pending_start_beat: Option<f64>,
    pub timeline_epoch: u64,
    pub timeline_revision: u64,
    pub is_master_hint: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkStartStopCommand {
    pub issuer_peer_id: String,
    pub target_playing: bool,
    pub trigger_time_us: u64,
    pub quantum_aligned_beat: Option<f64>,
    pub command_epoch: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkPhaseAlignmentReport {
    pub local_beat: f64,
    pub local_phase: f64,
    pub remote_beat: f64,
    pub remote_phase: f64,
    pub phase_error_beats: f64,
    pub is_locked: bool,
    pub recommended_shift_beats: f64,
    pub quantum_beats: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LinkSyncEvent {
    PeerJoined {
        peer_id: String,
        at_time_us: u64,
    },
    PeerExpired {
        peer_id: String,
        at_time_us: u64,
    },
    TempoChanged {
        from_bpm: f64,
        to_bpm: f64,
        at_time_us: u64,
        epoch: u64,
    },
    PhaseAligned {
        target_beat: f64,
        applied_shift_beats: f64,
        quantum_beats: f64,
        at_time_us: u64,
    },
    StartStopScheduled {
        target_playing: bool,
        trigger_beat: Option<f64>,
        trigger_time_us: u64,
        command_epoch: u64,
    },
    StartStopCommitted {
        is_playing: bool,
        at_time_us: u64,
        command_epoch: u64,
    },
    TimelineAdopted {
        from_peer_id: String,
        new_epoch: u64,
        new_revision: u64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkSessionSnapshot {
    pub session_id: String,
    pub config: LinkProtocolConfig,
    pub timeline: LinkTimeline,
    pub peers: BTreeMap<String, LinkPeerState>,
    pub is_playing: bool,
    pub transport_state: LinkTransportState,
    pub last_command_epoch: u64,
    pub last_time_us: u64,
    pub active_peer_count: usize,
    pub checksum: u64,
}

#[derive(Debug, Clone)]
pub struct LinkSessionEngine {
    session_id: String,
    config: LinkProtocolConfig,
    timeline: LinkTimeline,
    peers: BTreeMap<String, LinkPeerState>,
    muted_peers: BTreeSet<String>,
    is_playing: bool,
    transport_state: LinkTransportState,
    pending_command: Option<LinkStartStopCommand>,
    last_command_epoch: u64,
    last_time_us: u64,
    events: Vec<LinkSyncEvent>,
}

impl LinkSessionEngine {
    pub fn new(
        session_id: &str,
        initial_tempo_bpm: f64,
        initial_quantum_beats: f64,
        start_time_us: u64,
        config: LinkProtocolConfig,
    ) -> Result<Self, LinkSyncError> {
        validate_identifier(session_id, LinkSyncError::InvalidSessionId)?;
        let timeline = LinkTimeline::new(
            initial_tempo_bpm,
            0.0,
            start_time_us,
            initial_quantum_beats,
            &config,
        )?;
        Ok(Self {
            session_id: session_id.to_owned(),
            config,
            timeline,
            peers: BTreeMap::new(),
            muted_peers: BTreeSet::new(),
            is_playing: false,
            transport_state: LinkTransportState::Stopped,
            pending_command: None,
            last_command_epoch: 0,
            last_time_us: start_time_us,
            events: Vec::new(),
        })
    }

    fn advance_clock(&mut self, time_us: u64) -> Result<(), LinkSyncError> {
        if time_us < self.last_time_us {
            return Err(LinkSyncError::ClockWentBackwards);
        }
        self.last_time_us = time_us;
        Ok(())
    }

    pub fn register_peer(
        &mut self,
        peer_id: &str,
        session_id: &str,
        time_us: u64,
        latency_comp_us: i64,
        is_master_hint: bool,
    ) -> Result<(), LinkSyncError> {
        validate_identifier(peer_id, LinkSyncError::InvalidPeerId)?;
        validate_identifier(session_id, LinkSyncError::InvalidSessionId)?;
        if session_id != self.session_id {
            return Err(LinkSyncError::SessionMismatch);
        }
        if latency_comp_us.unsigned_abs() > (self.config.max_latency_comp_us as u64) {
            return Err(LinkSyncError::InvalidLatencyCompensation);
        }
        if self.peers.contains_key(peer_id) {
            return Err(LinkSyncError::PeerAlreadyRegistered);
        }
        if self.peers.len() >= self.config.max_peers {
            return Err(LinkSyncError::PeerLimitExceeded);
        }
        self.advance_clock(time_us)?;
        let peer = LinkPeerState {
            peer_id: peer_id.to_owned(),
            session_id: session_id.to_owned(),
            last_seen_us: time_us,
            estimated_offset_us: 0,
            clock_drift_ppm: 0.0,
            latency_comp_us,
            is_playing: self.is_playing,
            transport_state: self.transport_state,
            pending_start_beat: None,
            timeline_epoch: self.timeline.epoch,
            timeline_revision: self.timeline.revision,
            is_master_hint,
        };
        self.peers.insert(peer_id.to_owned(), peer);
        self.events.push(LinkSyncEvent::PeerJoined {
            peer_id: peer_id.to_owned(),
            at_time_us: time_us,
        });
        Ok(())
    }

    pub fn record_heartbeat(
        &mut self,
        peer_id: &str,
        time_us: u64,
        estimated_offset_us: i64,
        clock_drift_ppm: f64,
    ) -> Result<(), LinkSyncError> {
        if !clock_drift_ppm.is_finite() || clock_drift_ppm.abs() > self.config.max_clock_drift_ppm {
            return Err(LinkSyncError::InvalidClockDriftPpm);
        }
        if !self.peers.contains_key(peer_id) {
            return Err(LinkSyncError::PeerNotFound);
        }
        self.advance_clock(time_us)?;
        if let Some(peer) = self.peers.get_mut(peer_id) {
            peer.last_seen_us = time_us;
            peer.estimated_offset_us = estimated_offset_us;
            peer.clock_drift_ppm = clock_drift_ppm;
        }
        Ok(())
    }

    pub fn set_peer_muted(&mut self, peer_id: &str, muted: bool) -> Result<(), LinkSyncError> {
        if !self.peers.contains_key(peer_id) {
            return Err(LinkSyncError::PeerNotFound);
        }
        if muted {
            self.muted_peers.insert(peer_id.to_owned());
        } else {
            self.muted_peers.remove(peer_id);
        }
        Ok(())
    }

    pub fn prune_expired_peers(&mut self, now_us: u64) -> Result<Vec<String>, LinkSyncError> {
        self.advance_clock(now_us)?;
        let timeout = self.config.peer_timeout_us;
        let expired: Vec<String> = self
            .peers
            .iter()
            .filter_map(|(id, peer)| {
                if now_us.saturating_sub(peer.last_seen_us) > timeout {
                    Some(id.clone())
                } else {
                    None
                }
            })
            .collect();
        for peer_id in &expired {
            self.peers.remove(peer_id);
            self.muted_peers.remove(peer_id);
            self.events.push(LinkSyncEvent::PeerExpired {
                peer_id: peer_id.clone(),
                at_time_us: now_us,
            });
        }
        Ok(expired)
    }

    pub fn set_session_tempo(
        &mut self,
        new_tempo_bpm: f64,
        at_time_us: u64,
    ) -> Result<(), LinkSyncError> {
        self.advance_clock(at_time_us)?;
        let previous = self.timeline.tempo_bpm;
        self.timeline
            .set_tempo(new_tempo_bpm, at_time_us, &self.config)?;
        self.events.push(LinkSyncEvent::TempoChanged {
            from_bpm: previous,
            to_bpm: new_tempo_bpm,
            at_time_us,
            epoch: self.timeline.epoch,
        });
        Ok(())
    }

    pub fn apply_remote_timeline(
        &mut self,
        from_peer_id: &str,
        remote: &LinkTimeline,
        at_time_us: u64,
    ) -> Result<bool, LinkSyncError> {
        validate_tempo(remote.tempo_bpm, &self.config)?;
        validate_quantum(remote.quantum_beats, &self.config)?;
        if !remote.beat_origin.is_finite() {
            return Err(LinkSyncError::InvalidBeatPosition);
        }
        let is_master_hint = match self.peers.get(from_peer_id) {
            Some(peer) => peer.is_master_hint,
            None => return Err(LinkSyncError::PeerNotFound),
        };
        if self.muted_peers.contains(from_peer_id) {
            return Ok(false);
        }
        self.advance_clock(at_time_us)?;
        let adopt = match self.config.conflict_policy {
            LinkConflictPolicy::LatestEpochWins => {
                remote.epoch > self.timeline.epoch
                    || (remote.epoch == self.timeline.epoch
                        && remote.revision > self.timeline.revision)
            }
            LinkConflictPolicy::HighestRevisionWins => remote.revision > self.timeline.revision,
            LinkConflictPolicy::MasterTempoPriority => {
                is_master_hint || remote.epoch > self.timeline.epoch
            }
        };
        if !adopt {
            return Err(LinkSyncError::StaleTimelineEpoch);
        }
        self.timeline = remote.clone();
        if let Some(peer) = self.peers.get_mut(from_peer_id) {
            peer.timeline_epoch = remote.epoch;
            peer.timeline_revision = remote.revision;
            peer.last_seen_us = at_time_us;
        }
        self.events.push(LinkSyncEvent::TimelineAdopted {
            from_peer_id: from_peer_id.to_owned(),
            new_epoch: remote.epoch,
            new_revision: remote.revision,
        });
        Ok(true)
    }

    pub fn evaluate_phase_alignment(
        &self,
        local_time_us: u64,
        remote_timeline: &LinkTimeline,
        remote_offset_us: i64,
        remote_latency_us: i64,
        quantum_beats: f64,
    ) -> Result<LinkPhaseAlignmentReport, LinkSyncError> {
        validate_quantum(quantum_beats, &self.config)?;
        if remote_latency_us.unsigned_abs() > (self.config.max_latency_comp_us as u64) {
            return Err(LinkSyncError::InvalidLatencyCompensation);
        }
        let adjusted_signed =
            (local_time_us as i128) + (remote_offset_us as i128) - (remote_latency_us as i128);
        if adjusted_signed < 0 || adjusted_signed > (u64::MAX as i128) {
            return Err(LinkSyncError::InvalidTimestampUs);
        }
        let remote_time_us = adjusted_signed as u64;
        let local_beat = self.timeline.beat_at_time(local_time_us)?;
        let local_phase = positive_mod(local_beat, quantum_beats);
        let remote_beat = remote_timeline.beat_at_time(remote_time_us)?;
        let remote_phase = positive_mod(remote_beat, quantum_beats);
        let phase_error_beats = shortest_phase_delta(local_phase, remote_phase, quantum_beats);
        let is_locked = phase_error_beats.abs() <= self.config.phase_lock_tolerance_beats;
        Ok(LinkPhaseAlignmentReport {
            local_beat,
            local_phase,
            remote_beat,
            remote_phase,
            phase_error_beats,
            is_locked,
            recommended_shift_beats: -phase_error_beats,
            quantum_beats,
        })
    }

    pub fn align_phase_to_quantum(
        &mut self,
        target_beat: f64,
        at_time_us: u64,
        quantum_beats: f64,
    ) -> Result<f64, LinkSyncError> {
        self.advance_clock(at_time_us)?;
        let shift = self.timeline.request_beat_at_time(
            target_beat,
            at_time_us,
            quantum_beats,
            &self.config,
        )?;
        self.events.push(LinkSyncEvent::PhaseAligned {
            target_beat,
            applied_shift_beats: shift,
            quantum_beats,
            at_time_us,
        });
        Ok(shift)
    }

    pub fn schedule_start_stop(
        &mut self,
        issuer_peer_id: &str,
        target_playing: bool,
        request_time_us: u64,
        quantize_to_quantum: bool,
    ) -> Result<LinkStartStopCommand, LinkSyncError> {
        if !self.config.start_stop_sync_enabled {
            return Err(LinkSyncError::StartStopSyncDisabled);
        }
        if !self.peers.contains_key(issuer_peer_id) {
            return Err(LinkSyncError::PeerNotFound);
        }
        self.advance_clock(request_time_us)?;
        let (trigger_time_us, quantum_aligned_beat) = if quantize_to_quantum {
            let current_beat = self.timeline.beat_at_time(request_time_us)?;
            let next_beat = self
                .timeline
                .next_quantum_boundary_beat(current_beat, self.timeline.quantum_beats)?;
            let trigger = self.timeline.time_at_beat(next_beat)?;
            (trigger, Some(next_beat))
        } else {
            (request_time_us, None)
        };
        let next_epoch = self.last_command_epoch.saturating_add(1);
        self.last_command_epoch = next_epoch;
        let cmd = LinkStartStopCommand {
            issuer_peer_id: issuer_peer_id.to_owned(),
            target_playing,
            trigger_time_us,
            quantum_aligned_beat,
            command_epoch: next_epoch,
        };
        self.transport_state = if target_playing {
            LinkTransportState::ArmedStart
        } else {
            LinkTransportState::ArmedStop
        };
        self.pending_command = Some(cmd.clone());
        if let Some(peer) = self.peers.get_mut(issuer_peer_id) {
            peer.pending_start_beat = quantum_aligned_beat;
            peer.transport_state = self.transport_state;
        }
        self.events.push(LinkSyncEvent::StartStopScheduled {
            target_playing,
            trigger_beat: quantum_aligned_beat,
            trigger_time_us,
            command_epoch: next_epoch,
        });
        Ok(cmd)
    }

    pub fn commit_due_start_stop(
        &mut self,
        now_us: u64,
    ) -> Result<Option<LinkTransportState>, LinkSyncError> {
        self.advance_clock(now_us)?;
        let due = match &self.pending_command {
            Some(cmd) if now_us >= cmd.trigger_time_us => Some(cmd.clone()),
            _ => None,
        };
        let cmd = match due {
            Some(value) => value,
            None => return Ok(None),
        };
        self.pending_command = None;
        self.is_playing = cmd.target_playing;
        self.transport_state = if cmd.target_playing {
            LinkTransportState::Playing
        } else {
            LinkTransportState::Stopped
        };
        for peer in self.peers.values_mut() {
            peer.is_playing = self.is_playing;
            peer.transport_state = self.transport_state;
            peer.pending_start_beat = None;
        }
        self.events.push(LinkSyncEvent::StartStopCommitted {
            is_playing: self.is_playing,
            at_time_us: now_us,
            command_epoch: cmd.command_epoch,
        });
        Ok(Some(self.transport_state))
    }

    pub fn cancel_pending_start_stop(&mut self, now_us: u64) -> Result<bool, LinkSyncError> {
        self.advance_clock(now_us)?;
        if self.pending_command.take().is_none() {
            return Ok(false);
        }
        self.transport_state = if self.is_playing {
            LinkTransportState::Playing
        } else {
            LinkTransportState::Stopped
        };
        for peer in self.peers.values_mut() {
            peer.transport_state = self.transport_state;
            peer.pending_start_beat = None;
        }
        Ok(true)
    }

    pub fn compute_compensated_time_us(
        &self,
        raw_time_us: u64,
        peer_id: &str,
    ) -> Result<u64, LinkSyncError> {
        let peer = match self.peers.get(peer_id) {
            Some(value) => value,
            None => return Err(LinkSyncError::PeerNotFound),
        };
        let compensated = (raw_time_us as i128) + (peer.estimated_offset_us as i128)
            - (peer.latency_comp_us as i128);
        if compensated < 0 || compensated > (u64::MAX as i128) {
            return Err(LinkSyncError::InvalidTimestampUs);
        }
        Ok(compensated as u64)
    }

    pub fn active_peer_ids(&self) -> BTreeSet<String> {
        self.peers
            .keys()
            .filter(|id| !self.muted_peers.contains(*id))
            .cloned()
            .collect()
    }

    pub fn peer_count(&self) -> usize {
        self.peers.len()
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing
    }

    pub fn transport_state(&self) -> LinkTransportState {
        self.transport_state
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    pub fn config(&self) -> &LinkProtocolConfig {
        &self.config
    }

    pub fn timeline(&self) -> &LinkTimeline {
        &self.timeline
    }

    pub fn events(&self) -> &[LinkSyncEvent] {
        &self.events
    }

    pub fn clear_events(&mut self) {
        self.events.clear();
    }

    pub fn snapshot(&self) -> LinkSessionSnapshot {
        let checksum = compute_snapshot_checksum(
            &self.session_id,
            &self.timeline,
            &self.peers,
            self.is_playing,
            self.transport_state,
            self.last_command_epoch,
            self.last_time_us,
        );
        LinkSessionSnapshot {
            session_id: self.session_id.clone(),
            config: self.config.clone(),
            timeline: self.timeline.clone(),
            peers: self.peers.clone(),
            is_playing: self.is_playing,
            transport_state: self.transport_state,
            last_command_epoch: self.last_command_epoch,
            last_time_us: self.last_time_us,
            active_peer_count: self.peers.len(),
            checksum,
        }
    }

    pub fn restore_from_snapshot(snapshot: &LinkSessionSnapshot) -> Result<Self, LinkSyncError> {
        validate_identifier(&snapshot.session_id, LinkSyncError::InvalidSessionId)?;
        snapshot.config.validate()?;
        validate_tempo(snapshot.timeline.tempo_bpm, &snapshot.config)?;
        validate_quantum(snapshot.timeline.quantum_beats, &snapshot.config)?;
        if snapshot.active_peer_count != snapshot.peers.len() {
            return Err(LinkSyncError::SnapshotCorrupted);
        }
        let recomputed = compute_snapshot_checksum(
            &snapshot.session_id,
            &snapshot.timeline,
            &snapshot.peers,
            snapshot.is_playing,
            snapshot.transport_state,
            snapshot.last_command_epoch,
            snapshot.last_time_us,
        );
        if recomputed != snapshot.checksum {
            return Err(LinkSyncError::SnapshotCorrupted);
        }
        Ok(Self {
            session_id: snapshot.session_id.clone(),
            config: snapshot.config.clone(),
            timeline: snapshot.timeline.clone(),
            peers: snapshot.peers.clone(),
            muted_peers: BTreeSet::new(),
            is_playing: snapshot.is_playing,
            transport_state: snapshot.transport_state,
            pending_command: None,
            last_command_epoch: snapshot.last_command_epoch,
            last_time_us: snapshot.last_time_us,
            events: Vec::new(),
        })
    }

    pub fn primary_peer(&self) -> Result<&LinkPeerState, LinkSyncError> {
        if self.peers.is_empty() {
            return Err(LinkSyncError::EmptySession);
        }
        if let Some(master) = self.peers.values().find(|peer| peer.is_master_hint) {
            return Ok(master);
        }
        match self.peers.values().next() {
            Some(first) => Ok(first),
            None => Err(LinkSyncError::EmptySession),
        }
    }
}

#[cfg(test)]
mod tests;
