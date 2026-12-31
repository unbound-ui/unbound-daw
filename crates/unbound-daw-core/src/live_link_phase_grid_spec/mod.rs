use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 999.0;
const MIN_QUANTUM: u32 = 1;
const MAX_QUANTUM: u32 = 64;
const MAX_SUPPORTED_PEERS: usize = 64;
const MAX_ALLOWED_DRIFT_PPM: f64 = 5000.0;
const MIN_TOLERANCE_BEATS: f64 = 0.0001;
const MAX_TOLERANCE_BEATS: f64 = 0.5;
const CURRENT_SCHEMA_VERSION: u32 = 1;
const MICROS_PER_MINUTE: f64 = 60_000_000.0;
const MICROS_PER_SECOND: f64 = 1_000_000.0;
const MAX_ABS_CLOCK_OFFSET_MICROS: i64 = 60_000_000;

#[derive(Debug, Clone, PartialEq)]
pub enum PhaseLinkError {
    InvalidTempoBpm { value: f64 },
    InvalidQuantum { value: u32 },
    InvalidSessionBeat { value: f64 },
    InvalidTimestampMicros { value: u64 },
    InvalidClockOffsetMicros { value: i64 },
    InvalidStartStopTimestamp,
    InvalidSessionId,
    InvalidPeerId,
    PeerNotFound { id: String },
    DuplicatePeer { id: String },
    PeerCapacityExceeded { limit: usize },
    InvalidToleranceBeats { value: f64 },
    InvalidDriftPpm { value: f64 },
    InvalidPhaseAdjustment { value: f64 },
    InvalidSnapshotPayload,
    UnsupportedSchemaVersion { version: u32 },
    NoPeersInSession,
}

impl fmt::Display for PhaseLinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTempoBpm { value } => {
                write!(f, "速度值非法：{value} BPM，允许范围为 20.0 至 999.0")
            }
            Self::InvalidQuantum { value } => {
                write!(f, "节拍量化周期非法：{value}，允许范围为 1 至 64")
            }
            Self::InvalidSessionBeat { value } => {
                write!(f, "会话节拍位置非法：{value}，必须为有限非负值")
            }
            Self::InvalidTimestampMicros { value } => {
                write!(f, "时间戳非法：{value} 微秒")
            }
            Self::InvalidClockOffsetMicros { value } => {
                write!(f, "时钟偏移非法：{value} 微秒，超出允许同步窗口")
            }
            Self::InvalidStartStopTimestamp => {
                write!(f, "启停同步时间戳无效或早于当前状态")
            }
            Self::InvalidSessionId => write!(f, "会话标识不能为空或包含非法分隔符"),
            Self::InvalidPeerId => write!(f, "节点标识不能为空或包含非法分隔符"),
            Self::PeerNotFound { id } => write!(f, "未找到同步节点：{id}"),
            Self::DuplicatePeer { id } => write!(f, "同步节点标识重复：{id}"),
            Self::PeerCapacityExceeded { limit } => {
                write!(f, "同步节点数量超过上限：{limit}")
            }
            Self::InvalidToleranceBeats { value } => {
                write!(f, "锁相容差非法：{value} 拍，允许范围为 0.0001 至 0.5")
            }
            Self::InvalidDriftPpm { value } => {
                write!(f, "漂移阈值非法：{value} ppm，允许范围为 0.0 至 5000.0")
            }
            Self::InvalidPhaseAdjustment { value } => {
                write!(f, "相位微调值非法：{value} 拍，必须为有限数值")
            }
            Self::InvalidSnapshotPayload => write!(f, "节拍网格快照格式无效或字段缺失"),
            Self::UnsupportedSchemaVersion { version } => {
                write!(f, "不支持的快照架构版本：{version}")
            }
            Self::NoPeersInSession => write!(f, "当前会话中没有可用的远端同步节点"),
        }
    }
}

impl Error for PhaseLinkError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkPlayState {
    Stopped,
    Playing,
    CountIn,
}

impl LinkPlayState {
    fn as_code(self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Playing => "playing",
            Self::CountIn => "count_in",
        }
    }

    fn from_code(code: &str) -> Result<Self, PhaseLinkError> {
        match code {
            "stopped" => Ok(Self::Stopped),
            "playing" => Ok(Self::Playing),
            "count_in" => Ok(Self::CountIn),
            _ => Err(PhaseLinkError::InvalidSnapshotPayload),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkSyncMode {
    Independent,
    Follower,
    Leader,
    PeerConsensus,
}

impl LinkSyncMode {
    fn as_code(self) -> &'static str {
        match self {
            Self::Independent => "independent",
            Self::Follower => "follower",
            Self::Leader => "leader",
            Self::PeerConsensus => "peer_consensus",
        }
    }

    fn from_code(code: &str) -> Result<Self, PhaseLinkError> {
        match code {
            "independent" => Ok(Self::Independent),
            "follower" => Ok(Self::Follower),
            "leader" => Ok(Self::Leader),
            "peer_consensus" => Ok(Self::PeerConsensus),
            _ => Err(PhaseLinkError::InvalidSnapshotPayload),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseAlignmentPolicy {
    ImmediatePhaseSnap,
    QuantizedNextBeat,
    QuantizedNextBar,
    SmoothSlew,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkConfig {
    pub default_tempo_bpm: f64,
    pub default_quantum: u32,
    pub max_peers: usize,
    pub max_drift_ppm: f64,
    pub phase_lock_tolerance_beats: f64,
    pub stale_peer_timeout_micros: u64,
    pub sync_start_stop: bool,
    pub alignment_policy: PhaseAlignmentPolicy,
}

impl Default for LinkConfig {
    fn default() -> Self {
        Self {
            default_tempo_bpm: 120.0,
            default_quantum: 4,
            max_peers: 16,
            max_drift_ppm: 500.0,
            phase_lock_tolerance_beats: 0.01,
            stale_peer_timeout_micros: 5_000_000,
            sync_start_stop: true,
            alignment_policy: PhaseAlignmentPolicy::QuantizedNextBar,
        }
    }
}

impl LinkConfig {
    pub fn validate(&self) -> Result<(), PhaseLinkError> {
        validate_tempo(self.default_tempo_bpm)?;
        validate_quantum(self.default_quantum)?;
        if self.max_peers == 0 || self.max_peers > MAX_SUPPORTED_PEERS {
            return Err(PhaseLinkError::PeerCapacityExceeded {
                limit: MAX_SUPPORTED_PEERS,
            });
        }
        if !self.max_drift_ppm.is_finite()
            || self.max_drift_ppm < 0.0
            || self.max_drift_ppm > MAX_ALLOWED_DRIFT_PPM
        {
            return Err(PhaseLinkError::InvalidDriftPpm {
                value: self.max_drift_ppm,
            });
        }
        if !self.phase_lock_tolerance_beats.is_finite()
            || self.phase_lock_tolerance_beats < MIN_TOLERANCE_BEATS
            || self.phase_lock_tolerance_beats > MAX_TOLERANCE_BEATS
        {
            return Err(PhaseLinkError::InvalidToleranceBeats {
                value: self.phase_lock_tolerance_beats,
            });
        }
        if self.stale_peer_timeout_micros == 0 {
            return Err(PhaseLinkError::InvalidTimestampMicros { value: 0 });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineState {
    pub tempo_bpm: f64,
    pub beat_origin: f64,
    pub time_origin_micros: u64,
}

impl TimelineState {
    pub fn new(
        tempo_bpm: f64,
        beat_origin: f64,
        time_origin_micros: u64,
    ) -> Result<Self, PhaseLinkError> {
        validate_tempo(tempo_bpm)?;
        validate_beat(beat_origin)?;
        Ok(Self {
            tempo_bpm,
            beat_origin,
            time_origin_micros,
        })
    }

    pub fn beats_per_second(&self) -> f64 {
        self.tempo_bpm / 60.0
    }

    pub fn micros_per_beat(&self) -> f64 {
        MICROS_PER_MINUTE / self.tempo_bpm
    }

    pub fn beat_at_time(&self, time_micros: u64, quantum: u32) -> Result<f64, PhaseLinkError> {
        validate_quantum(quantum)?;
        let elapsed_micros = time_micros as f64 - self.time_origin_micros as f64;
        let beat = self.beat_origin + elapsed_micros / self.micros_per_beat();
        if !beat.is_finite() {
            return Err(PhaseLinkError::InvalidSessionBeat { value: beat });
        }
        Ok(beat)
    }

    pub fn phase_at_time(&self, time_micros: u64, quantum: u32) -> Result<f64, PhaseLinkError> {
        let beat = self.beat_at_time(time_micros, quantum)?;
        wrap_phase(beat, quantum)
    }

    pub fn time_at_beat(&self, beat: f64, quantum: u32) -> Result<u64, PhaseLinkError> {
        validate_quantum(quantum)?;
        if !beat.is_finite() {
            return Err(PhaseLinkError::InvalidSessionBeat { value: beat });
        }
        let delta_beats = beat - self.beat_origin;
        let target_micros = self.time_origin_micros as f64 + delta_beats * self.micros_per_beat();
        if !target_micros.is_finite() || target_micros < 0.0 || target_micros > u64::MAX as f64 {
            return Err(PhaseLinkError::InvalidTimestampMicros {
                value: target_micros.max(0.0) as u64,
            });
        }
        Ok(target_micros.round() as u64)
    }

    pub fn request_tempo(
        &mut self,
        tempo_bpm: f64,
        at_time_micros: u64,
    ) -> Result<(), PhaseLinkError> {
        validate_tempo(tempo_bpm)?;
        let current_beat = self.beat_at_time(at_time_micros, 4)?;
        self.tempo_bpm = tempo_bpm;
        self.beat_origin = current_beat.max(0.0);
        self.time_origin_micros = at_time_micros;
        Ok(())
    }

    pub fn force_beat_at_time(
        &mut self,
        beat: f64,
        time_micros: u64,
        quantum: u32,
    ) -> Result<(), PhaseLinkError> {
        validate_quantum(quantum)?;
        validate_beat(beat)?;
        self.beat_origin = beat;
        self.time_origin_micros = time_micros;
        Ok(())
    }

    pub fn request_beat_at_time(
        &mut self,
        target_beat: f64,
        time_micros: u64,
        quantum: u32,
    ) -> Result<(), PhaseLinkError> {
        validate_quantum(quantum)?;
        validate_beat(target_beat)?;
        let current_phase = self.phase_at_time(time_micros, quantum)?;
        let target_phase = wrap_phase(target_beat, quantum)?;
        let delta = shortest_phase_delta(current_phase, target_phase, quantum)?;
        let current_beat = self.beat_at_time(time_micros, quantum)?;
        self.beat_origin = (current_beat + delta).max(0.0);
        self.time_origin_micros = time_micros;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkPeerState {
    pub peer_id: String,
    pub display_name: String,
    pub timeline: TimelineState,
    pub play_state: LinkPlayState,
    pub start_stop_time_micros: u64,
    pub clock_offset_micros: i64,
    pub round_trip_micros: u64,
    pub last_heartbeat_micros: u64,
    pub quantum: u32,
    pub is_local: bool,
}

impl LinkPeerState {
    pub fn validate(&self) -> Result<(), PhaseLinkError> {
        validate_id(&self.peer_id, true)?;
        validate_tempo(self.timeline.tempo_bpm)?;
        validate_beat(self.timeline.beat_origin)?;
        validate_quantum(self.quantum)?;
        if self.clock_offset_micros.abs() > MAX_ABS_CLOCK_OFFSET_MICROS {
            return Err(PhaseLinkError::InvalidClockOffsetMicros {
                value: self.clock_offset_micros,
            });
        }
        Ok(())
    }

    pub fn mapped_time_micros(&self, local_time_micros: u64) -> Result<u64, PhaseLinkError> {
        let mapped = local_time_micros as i128 + self.clock_offset_micros as i128;
        if mapped < 0 || mapped > u64::MAX as i128 {
            return Err(PhaseLinkError::InvalidTimestampMicros {
                value: local_time_micros,
            });
        }
        Ok(mapped as u64)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseDriftReport {
    pub peer_id: String,
    pub local_beat: f64,
    pub peer_beat: f64,
    pub phase_error_beats: f64,
    pub phase_error_micros: i64,
    pub tempo_delta_bpm: f64,
    pub drift_ppm: f64,
    pub in_phase_lock: bool,
    pub requires_slew: bool,
    pub recommended_slew_beats: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatGridSnapshot {
    pub schema_version: u32,
    pub session_id: String,
    pub tempo_bpm: f64,
    pub quantum: u32,
    pub beat_origin: f64,
    pub time_origin_micros: u64,
    pub play_state: LinkPlayState,
    pub start_stop_time_micros: u64,
    pub sync_mode: LinkSyncMode,
    pub peer_count: usize,
}

impl BeatGridSnapshot {
    pub fn encode(&self) -> Result<String, PhaseLinkError> {
        if self.schema_version != CURRENT_SCHEMA_VERSION {
            return Err(PhaseLinkError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        validate_id(&self.session_id, false)?;
        validate_tempo(self.tempo_bpm)?;
        validate_quantum(self.quantum)?;
        validate_beat(self.beat_origin)?;
        let encoded = format!(
            "schema_version={}\nsession_id={}\ntempo_bpm={:.6}\nquantum={}\nbeat_origin={:.9}\ntime_origin_micros={}\nplay_state={}\nstart_stop_time_micros={}\nsync_mode={}\npeer_count={}",
            self.schema_version,
            self.session_id,
            self.tempo_bpm,
            self.quantum,
            self.beat_origin,
            self.time_origin_micros,
            self.play_state.as_code(),
            self.start_stop_time_micros,
            self.sync_mode.as_code(),
            self.peer_count,
        );
        Ok(encoded)
    }

    pub fn decode(raw: &str) -> Result<Self, PhaseLinkError> {
        let mut fields = BTreeMap::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let (key, value) = trimmed
                .split_once('=')
                .ok_or(PhaseLinkError::InvalidSnapshotPayload)?;
            fields.insert(key.trim(), value.trim());
        }

        let schema_version = fields
            .get("schema_version")
            .ok_or(PhaseLinkError::InvalidSnapshotPayload)?
            .parse::<u32>()
            .map_err(|_| PhaseLinkError::InvalidSnapshotPayload)?;
        if schema_version != CURRENT_SCHEMA_VERSION {
            return Err(PhaseLinkError::UnsupportedSchemaVersion {
                version: schema_version,
            });
        }

        let session_id = fields
            .get("session_id")
            .ok_or(PhaseLinkError::InvalidSnapshotPayload)?
            .to_string();
        validate_id(&session_id, false)?;

        let tempo_bpm = fields
            .get("tempo_bpm")
            .ok_or(PhaseLinkError::InvalidSnapshotPayload)?
            .parse::<f64>()
            .map_err(|_| PhaseLinkError::InvalidSnapshotPayload)?;
        validate_tempo(tempo_bpm)?;

        let quantum = fields
            .get("quantum")
            .ok_or(PhaseLinkError::InvalidSnapshotPayload)?
            .parse::<u32>()
            .map_err(|_| PhaseLinkError::InvalidSnapshotPayload)?;
        validate_quantum(quantum)?;

        let beat_origin = fields
            .get("beat_origin")
            .ok_or(PhaseLinkError::InvalidSnapshotPayload)?
            .parse::<f64>()
            .map_err(|_| PhaseLinkError::InvalidSnapshotPayload)?;
        validate_beat(beat_origin)?;

        let time_origin_micros = fields
            .get("time_origin_micros")
            .ok_or(PhaseLinkError::InvalidSnapshotPayload)?
            .parse::<u64>()
            .map_err(|_| PhaseLinkError::InvalidSnapshotPayload)?;

        let play_state_code = fields
            .get("play_state")
            .ok_or(PhaseLinkError::InvalidSnapshotPayload)?;
        let play_state = LinkPlayState::from_code(play_state_code)?;

        let start_stop_time_micros = fields
            .get("start_stop_time_micros")
            .ok_or(PhaseLinkError::InvalidSnapshotPayload)?
            .parse::<u64>()
            .map_err(|_| PhaseLinkError::InvalidSnapshotPayload)?;

        let sync_mode_code = fields
            .get("sync_mode")
            .ok_or(PhaseLinkError::InvalidSnapshotPayload)?;
        let sync_mode = LinkSyncMode::from_code(sync_mode_code)?;

        let peer_count = fields
            .get("peer_count")
            .ok_or(PhaseLinkError::InvalidSnapshotPayload)?
            .parse::<usize>()
            .map_err(|_| PhaseLinkError::InvalidSnapshotPayload)?;

        Ok(Self {
            schema_version,
            session_id,
            tempo_bpm,
            quantum,
            beat_origin,
            time_origin_micros,
            play_state,
            start_stop_time_micros,
            sync_mode,
            peer_count,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkSession {
    pub session_id: String,
    pub config: LinkConfig,
    pub sync_mode: LinkSyncMode,
    pub timeline: TimelineState,
    pub quantum: u32,
    pub play_state: LinkPlayState,
    pub start_stop_time_micros: u64,
    peers: BTreeMap<String, LinkPeerState>,
}

impl LinkSession {
    pub fn new(session_id: String, config: LinkConfig) -> Result<Self, PhaseLinkError> {
        validate_id(&session_id, false)?;
        config.validate()?;
        let timeline = TimelineState::new(config.default_tempo_bpm, 0.0, 0)?;
        let quantum = config.default_quantum;
        Ok(Self {
            session_id,
            config,
            sync_mode: LinkSyncMode::PeerConsensus,
            timeline,
            quantum,
            play_state: LinkPlayState::Stopped,
            start_stop_time_micros: 0,
            peers: BTreeMap::new(),
        })
    }

    pub fn set_sync_mode(&mut self, mode: LinkSyncMode) {
        self.sync_mode = mode;
    }

    pub fn set_quantum(&mut self, quantum: u32) -> Result<(), PhaseLinkError> {
        validate_quantum(quantum)?;
        self.quantum = quantum;
        Ok(())
    }

    pub fn set_tempo(&mut self, tempo_bpm: f64, at_time_micros: u64) -> Result<(), PhaseLinkError> {
        self.timeline.request_tempo(tempo_bpm, at_time_micros)
    }

    pub fn set_play_state(
        &mut self,
        state: LinkPlayState,
        at_time_micros: u64,
    ) -> Result<(), PhaseLinkError> {
        if at_time_micros < self.start_stop_time_micros {
            return Err(PhaseLinkError::InvalidStartStopTimestamp);
        }
        self.play_state = state;
        self.start_stop_time_micros = at_time_micros;
        Ok(())
    }

    pub fn upsert_peer(&mut self, peer: LinkPeerState) -> Result<(), PhaseLinkError> {
        peer.validate()?;
        if !self.peers.contains_key(&peer.peer_id) && self.peers.len() >= self.config.max_peers {
            return Err(PhaseLinkError::PeerCapacityExceeded {
                limit: self.config.max_peers,
            });
        }
        self.peers.insert(peer.peer_id.clone(), peer);
        Ok(())
    }

    pub fn remove_peer(&mut self, peer_id: &str) -> Result<LinkPeerState, PhaseLinkError> {
        self.peers
            .remove(peer_id)
            .ok_or_else(|| PhaseLinkError::PeerNotFound {
                id: peer_id.to_string(),
            })
    }

    pub fn get_peer(&self, peer_id: &str) -> Option<&LinkPeerState> {
        self.peers.get(peer_id)
    }

    pub fn peer_count(&self) -> usize {
        self.peers.len()
    }

    pub fn prune_stale_peers(&mut self, now_micros: u64) -> Vec<String> {
        let timeout = self.config.stale_peer_timeout_micros;
        let stale_ids: Vec<String> = self
            .peers
            .iter()
            .filter(|(_, peer)| {
                !peer.is_local && now_micros.saturating_sub(peer.last_heartbeat_micros) > timeout
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in &stale_ids {
            self.peers.remove(id);
        }
        stale_ids
    }

    pub fn beat_at_time(&self, time_micros: u64) -> Result<f64, PhaseLinkError> {
        self.timeline.beat_at_time(time_micros, self.quantum)
    }

    pub fn phase_at_time(&self, time_micros: u64) -> Result<f64, PhaseLinkError> {
        self.timeline.phase_at_time(time_micros, self.quantum)
    }

    pub fn time_at_beat(&self, beat: f64) -> Result<u64, PhaseLinkError> {
        self.timeline.time_at_beat(beat, self.quantum)
    }

    pub fn next_quantized_beat(
        &self,
        time_micros: u64,
        subdivision: u32,
    ) -> Result<f64, PhaseLinkError> {
        validate_quantum(subdivision)?;
        let current = self.beat_at_time(time_micros)?;
        let step = subdivision as f64;
        let next = (current / step).ceil() * step;
        if !next.is_finite() {
            return Err(PhaseLinkError::InvalidSessionBeat { value: next });
        }
        Ok(next)
    }

    pub fn evaluate_peer_drift(
        &self,
        peer_id: &str,
        now_micros: u64,
    ) -> Result<PhaseDriftReport, PhaseLinkError> {
        let peer = self
            .peers
            .get(peer_id)
            .ok_or_else(|| PhaseLinkError::PeerNotFound {
                id: peer_id.to_string(),
            })?;
        let local_beat = self.timeline.beat_at_time(now_micros, self.quantum)?;
        let local_phase = wrap_phase(local_beat, self.quantum)?;
        let mapped_peer_time = peer.mapped_time_micros(now_micros)?;
        let peer_beat = peer.timeline.beat_at_time(mapped_peer_time, self.quantum)?;
        let peer_phase = wrap_phase(peer_beat, self.quantum)?;

        let phase_error_beats = shortest_phase_delta(local_phase, peer_phase, self.quantum)?;
        let phase_error_micros =
            (phase_error_beats * self.timeline.micros_per_beat()).round() as i64;
        let tempo_delta_bpm = peer.timeline.tempo_bpm - self.timeline.tempo_bpm;
        let drift_ppm = (tempo_delta_bpm / self.timeline.tempo_bpm) * MICROS_PER_SECOND;
        let in_phase_lock = phase_error_beats.abs() <= self.config.phase_lock_tolerance_beats
            && drift_ppm.abs() <= self.config.max_drift_ppm;
        let requires_slew = !in_phase_lock;
        let recommended_slew_beats = if requires_slew {
            match self.config.alignment_policy {
                PhaseAlignmentPolicy::ImmediatePhaseSnap => phase_error_beats,
                PhaseAlignmentPolicy::QuantizedNextBeat => {
                    let frac = local_beat.fract();
                    if frac < 0.0 { -frac } else { 1.0 - frac }
                }
                PhaseAlignmentPolicy::QuantizedNextBar => {
                    let q = self.quantum as f64;
                    let remaining = q - local_phase;
                    if remaining >= q { 0.0 } else { remaining }
                }
                PhaseAlignmentPolicy::SmoothSlew => (phase_error_beats * 0.25).clamp(-0.125, 0.125),
            }
        } else {
            0.0
        };

        Ok(PhaseDriftReport {
            peer_id: peer.peer_id.clone(),
            local_beat,
            peer_beat,
            phase_error_beats,
            phase_error_micros,
            tempo_delta_bpm,
            drift_ppm,
            in_phase_lock,
            requires_slew,
            recommended_slew_beats,
        })
    }

    pub fn evaluate_all_drifts(
        &self,
        now_micros: u64,
    ) -> Result<Vec<PhaseDriftReport>, PhaseLinkError> {
        let mut reports = Vec::with_capacity(self.peers.len());
        for peer_id in self.peers.keys() {
            reports.push(self.evaluate_peer_drift(peer_id, now_micros)?);
        }
        Ok(reports)
    }

    pub fn apply_phase_alignment(
        &mut self,
        peer_id: &str,
        now_micros: u64,
    ) -> Result<f64, PhaseLinkError> {
        if self.sync_mode == LinkSyncMode::Independent || self.sync_mode == LinkSyncMode::Leader {
            return Ok(0.0);
        }
        let report = self.evaluate_peer_drift(peer_id, now_micros)?;
        if !report.requires_slew {
            return Ok(0.0);
        }
        let adjustment = report.recommended_slew_beats;
        if !adjustment.is_finite() {
            return Err(PhaseLinkError::InvalidPhaseAdjustment { value: adjustment });
        }
        let current_beat = self.timeline.beat_at_time(now_micros, self.quantum)?;
        self.timeline.beat_origin = (current_beat + adjustment).max(0.0);
        self.timeline.time_origin_micros = now_micros;
        Ok(adjustment)
    }

    pub fn reconcile_consensus_tempo(&mut self, now_micros: u64) -> Result<f64, PhaseLinkError> {
        if self.peers.is_empty() {
            return Err(PhaseLinkError::NoPeersInSession);
        }
        let mut total = self.timeline.tempo_bpm;
        let mut count = 1usize;
        for peer in self.peers.values() {
            total += peer.timeline.tempo_bpm;
            count += 1;
        }
        let avg_tempo = (total / count as f64).clamp(MIN_TEMPO_BPM, MAX_TEMPO_BPM);
        self.timeline.request_tempo(avg_tempo, now_micros)?;
        Ok(avg_tempo)
    }

    pub fn adopt_remote_start_stop(&mut self, peer_id: &str) -> Result<bool, PhaseLinkError> {
        if !self.config.sync_start_stop {
            return Ok(false);
        }
        let peer = self
            .peers
            .get(peer_id)
            .ok_or_else(|| PhaseLinkError::PeerNotFound {
                id: peer_id.to_string(),
            })?;
        if peer.start_stop_time_micros > self.start_stop_time_micros {
            self.play_state = peer.play_state;
            self.start_stop_time_micros = peer.start_stop_time_micros;
            return Ok(true);
        }
        Ok(false)
    }

    pub fn snapshot(&self) -> BeatGridSnapshot {
        BeatGridSnapshot {
            schema_version: CURRENT_SCHEMA_VERSION,
            session_id: self.session_id.clone(),
            tempo_bpm: self.timeline.tempo_bpm,
            quantum: self.quantum,
            beat_origin: self.timeline.beat_origin,
            time_origin_micros: self.timeline.time_origin_micros,
            play_state: self.play_state,
            start_stop_time_micros: self.start_stop_time_micros,
            sync_mode: self.sync_mode,
            peer_count: self.peers.len(),
        }
    }

    pub fn restore_snapshot(&mut self, snapshot: &BeatGridSnapshot) -> Result<(), PhaseLinkError> {
        if snapshot.schema_version != CURRENT_SCHEMA_VERSION {
            return Err(PhaseLinkError::UnsupportedSchemaVersion {
                version: snapshot.schema_version,
            });
        }
        validate_id(&snapshot.session_id, false)?;
        let timeline = TimelineState::new(
            snapshot.tempo_bpm,
            snapshot.beat_origin,
            snapshot.time_origin_micros,
        )?;
        validate_quantum(snapshot.quantum)?;
        self.session_id = snapshot.session_id.clone();
        self.timeline = timeline;
        self.quantum = snapshot.quantum;
        self.play_state = snapshot.play_state;
        self.start_stop_time_micros = snapshot.start_stop_time_micros;
        self.sync_mode = snapshot.sync_mode;
        Ok(())
    }
}

pub fn wrap_phase(beat: f64, quantum: u32) -> Result<f64, PhaseLinkError> {
    validate_quantum(quantum)?;
    if !beat.is_finite() {
        return Err(PhaseLinkError::InvalidSessionBeat { value: beat });
    }
    let q = quantum as f64;
    let wrapped = beat.rem_euclid(q);
    if wrapped >= q { Ok(0.0) } else { Ok(wrapped) }
}

pub fn shortest_phase_delta(
    from_phase: f64,
    to_phase: f64,
    quantum: u32,
) -> Result<f64, PhaseLinkError> {
    validate_quantum(quantum)?;
    if !from_phase.is_finite() {
        return Err(PhaseLinkError::InvalidSessionBeat { value: from_phase });
    }
    if !to_phase.is_finite() {
        return Err(PhaseLinkError::InvalidSessionBeat { value: to_phase });
    }
    let q = quantum as f64;
    let half = q * 0.5;
    let mut delta = (to_phase - from_phase).rem_euclid(q);
    if delta >= half {
        delta -= q;
    }
    Ok(delta)
}

pub fn estimate_clock_offset_micros(
    t_send: u64,
    t_remote_recv: u64,
    t_remote_send: u64,
    t_recv: u64,
) -> Result<(i64, u64), PhaseLinkError> {
    if t_recv < t_send || t_remote_send < t_remote_recv {
        return Err(PhaseLinkError::InvalidTimestampMicros { value: t_recv });
    }
    let total_elapsed = (t_recv - t_send) as i128;
    let remote_dwell = (t_remote_send - t_remote_recv) as i128;
    let rtt = (total_elapsed - remote_dwell).max(0);
    let offset =
        ((t_remote_recv as i128 - t_send as i128) + (t_remote_send as i128 - t_recv as i128)) / 2;
    if offset.abs() > MAX_ABS_CLOCK_OFFSET_MICROS as i128 {
        return Err(PhaseLinkError::InvalidClockOffsetMicros {
            value: offset.clamp(i64::MIN as i128, i64::MAX as i128) as i64,
        });
    }
    Ok((offset as i64, rtt as u64))
}

fn validate_tempo(tempo_bpm: f64) -> Result<(), PhaseLinkError> {
    if !tempo_bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&tempo_bpm) {
        return Err(PhaseLinkError::InvalidTempoBpm { value: tempo_bpm });
    }
    Ok(())
}

fn validate_quantum(quantum: u32) -> Result<(), PhaseLinkError> {
    if !(MIN_QUANTUM..=MAX_QUANTUM).contains(&quantum) {
        return Err(PhaseLinkError::InvalidQuantum { value: quantum });
    }
    Ok(())
}

fn validate_beat(beat: f64) -> Result<(), PhaseLinkError> {
    if !beat.is_finite() || beat < 0.0 {
        return Err(PhaseLinkError::InvalidSessionBeat { value: beat });
    }
    Ok(())
}

fn validate_id(value: &str, is_peer: bool) -> Result<(), PhaseLinkError> {
    let valid = !value.trim().is_empty()
        && !value.contains('\n')
        && !value.contains('\r')
        && !value.contains('=');
    if !valid {
        return Err(if is_peer {
            PhaseLinkError::InvalidPeerId
        } else {
            PhaseLinkError::InvalidSessionId
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
