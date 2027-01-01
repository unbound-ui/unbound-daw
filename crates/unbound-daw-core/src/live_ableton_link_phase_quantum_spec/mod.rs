use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 999.0;
const DEFAULT_TEMPO_BPM: f64 = 120.0;
const MIN_QUANTUM: f64 = 0.25;
const MAX_QUANTUM: f64 = 64.0;
const DEFAULT_QUANTUM: f64 = 4.0;
const MICROSECONDS_PER_MINUTE: f64 = 60_000_000.0;
const DEFAULT_PEER_TIMEOUT_US: i64 = 5_000_000;
const DEFAULT_DRIFT_WINDOW_SIZE: usize = 7;
const MAX_DRIFT_WINDOW_SIZE: usize = 64;
const DEFAULT_SMOOTHING_ALPHA: f64 = 0.25;
const DEFAULT_MAX_STEP_US: i64 = 2_000_000;
const DEFAULT_MAX_PEERS: usize = 64;

pub fn tempo_bpm_bounds() -> (f64, f64) {
    (MIN_TEMPO_BPM, MAX_TEMPO_BPM)
}

pub fn quantum_bounds() -> (f64, f64) {
    (MIN_QUANTUM, MAX_QUANTUM)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveLinkError {
    InvalidTempo { bpm_millibpm: i64 },
    NonFiniteValue,
    InvalidQuantum,
    InvalidBeatValue,
    InvalidPeerId,
    PeerNotFound { peer_id: String },
    PeerLimitExceeded { max_peers: usize },
    InvalidTimeout,
    InvalidWindowSize,
    InvalidSmoothingAlpha,
    InvalidMaxStepUs,
    StartStopSyncDisabled,
    StaleStateTimestamp { incoming_us: i64, current_us: i64 },
    EmptySampleWindow,
    InvalidClockOffset,
}

impl fmt::Display for LiveLinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTempo { bpm_millibpm } => {
                write!(
                    f,
                    "节拍速度无效（千分拍每分钟：{}），必须在允许范围内",
                    bpm_millibpm
                )
            }
            Self::NonFiniteValue => {
                write!(f, "输入数值必须为有限实数，不能为非数字或无穷大")
            }
            Self::InvalidQuantum => {
                write!(f, "小节量子值无效，必须为有限正数且处于允许范围内")
            }
            Self::InvalidBeatValue => {
                write!(f, "节拍位置无效，必须为有限实数")
            }
            Self::InvalidPeerId => {
                write!(f, "同步节点标识无效，不能为空或仅包含空白字符")
            }
            Self::PeerNotFound { peer_id } => {
                write!(f, "未找到指定的同步节点：{}", peer_id)
            }
            Self::PeerLimitExceeded { max_peers } => {
                write!(f, "同步节点数量已达到上限：{}", max_peers)
            }
            Self::InvalidTimeout => {
                write!(f, "节点心跳超时阈值无效，必须大于零")
            }
            Self::InvalidWindowSize => {
                write!(f, "时钟偏移平滑窗口大小无效，必须处于允许范围内")
            }
            Self::InvalidSmoothingAlpha => {
                write!(f, "时钟漂移平滑系数无效，必须大于零且不超过一")
            }
            Self::InvalidMaxStepUs => {
                write!(f, "单步时钟偏移限幅无效，必须大于零")
            }
            Self::StartStopSyncDisabled => {
                write!(f, "当前会话未启用起止同步功能")
            }
            Self::StaleStateTimestamp {
                incoming_us,
                current_us,
            } => {
                write!(
                    f,
                    "收到的起止状态时间戳（{}）落后于当前生效时间戳（{}）",
                    incoming_us, current_us
                )
            }
            Self::EmptySampleWindow => {
                write!(f, "时钟偏移样本窗口为空，无法计算中位偏移")
            }
            Self::InvalidClockOffset => {
                write!(f, "时钟偏移量超出可表示范围或不可计算")
            }
        }
    }
}

impl Error for LiveLinkError {}

fn validate_tempo(bpm: f64) -> Result<f64, LiveLinkError> {
    if !bpm.is_finite() {
        return Err(LiveLinkError::NonFiniteValue);
    }
    if !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&bpm) {
        let millibpm = (bpm * 1000.0).round() as i64;
        return Err(LiveLinkError::InvalidTempo {
            bpm_millibpm: millibpm,
        });
    }
    Ok(bpm)
}

pub fn validate_quantum(quantum: f64) -> Result<f64, LiveLinkError> {
    if !quantum.is_finite() {
        return Err(LiveLinkError::NonFiniteValue);
    }
    if !(MIN_QUANTUM..=MAX_QUANTUM).contains(&quantum) {
        return Err(LiveLinkError::InvalidQuantum);
    }
    Ok(quantum)
}

fn validate_beat(beat: f64) -> Result<f64, LiveLinkError> {
    if !beat.is_finite() {
        return Err(LiveLinkError::InvalidBeatValue);
    }
    Ok(beat)
}

fn validate_peer_id(peer_id: &str) -> Result<String, LiveLinkError> {
    let trimmed = peer_id.trim();
    if trimmed.is_empty() {
        return Err(LiveLinkError::InvalidPeerId);
    }
    Ok(trimmed.to_string())
}

fn normalize_phase(beat: f64, quantum: f64) -> f64 {
    let rem = beat.rem_euclid(quantum);
    if rem >= quantum || rem == 0.0 {
        0.0
    } else {
        rem
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatAlignmentReport {
    pub previous_beat: f64,
    pub applied_beat: f64,
    pub phase_delta_beats: f64,
    pub prevented_backward_jump: bool,
    pub forced: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkTimeline {
    beat_origin: f64,
    time_origin_us: i64,
    tempo_bpm: f64,
}

impl LinkTimeline {
    pub fn new(
        beat_origin: f64,
        time_origin_us: i64,
        tempo_bpm: f64,
    ) -> Result<Self, LiveLinkError> {
        let valid_beat = validate_beat(beat_origin)?;
        let valid_tempo = validate_tempo(tempo_bpm)?;
        Ok(Self {
            beat_origin: valid_beat,
            time_origin_us,
            tempo_bpm: valid_tempo,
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

    pub fn micros_per_beat(&self) -> f64 {
        MICROSECONDS_PER_MINUTE / self.tempo_bpm
    }

    pub fn beat_at_time(&self, time_us: i64) -> f64 {
        let delta_us = (time_us as i128 - self.time_origin_us as i128) as f64;
        self.beat_origin + (delta_us * self.tempo_bpm) / MICROSECONDS_PER_MINUTE
    }

    pub fn time_at_beat(&self, beat: f64) -> Result<i64, LiveLinkError> {
        let valid_beat = validate_beat(beat)?;
        let delta_beats = valid_beat - self.beat_origin;
        let delta_us = (delta_beats * MICROSECONDS_PER_MINUTE) / self.tempo_bpm;
        if !delta_us.is_finite() {
            return Err(LiveLinkError::NonFiniteValue);
        }
        let target_us = self.time_origin_us as f64 + delta_us.round();
        if !target_us.is_finite() || target_us < i64::MIN as f64 || target_us > i64::MAX as f64 {
            return Err(LiveLinkError::InvalidClockOffset);
        }
        Ok(target_us as i64)
    }

    pub fn set_tempo(&mut self, new_tempo_bpm: f64, at_time_us: i64) -> Result<(), LiveLinkError> {
        let valid_tempo = validate_tempo(new_tempo_bpm)?;
        let anchor_beat = self.beat_at_time(at_time_us);
        self.beat_origin = anchor_beat;
        self.time_origin_us = at_time_us;
        self.tempo_bpm = valid_tempo;
        Ok(())
    }

    pub fn phase_at_time(&self, time_us: i64, quantum: f64) -> Result<f64, LiveLinkError> {
        let valid_quantum = validate_quantum(quantum)?;
        let beat = self.beat_at_time(time_us);
        Ok(normalize_phase(beat, valid_quantum))
    }

    pub fn quantum_index_at_time(&self, time_us: i64, quantum: f64) -> Result<i64, LiveLinkError> {
        let valid_quantum = validate_quantum(quantum)?;
        let beat = self.beat_at_time(time_us);
        let idx = (beat / valid_quantum).floor();
        if !idx.is_finite() || idx < i64::MIN as f64 || idx > i64::MAX as f64 {
            return Err(LiveLinkError::InvalidBeatValue);
        }
        Ok(idx as i64)
    }

    pub fn time_at_next_quantum_boundary(
        &self,
        time_us: i64,
        quantum: f64,
    ) -> Result<i64, LiveLinkError> {
        let valid_quantum = validate_quantum(quantum)?;
        let beat = self.beat_at_time(time_us);
        let phase = normalize_phase(beat, valid_quantum);
        let next_beat = if phase == 0.0 {
            beat
        } else {
            beat + (valid_quantum - phase)
        };
        self.time_at_beat(next_beat)
    }

    pub fn request_beat_at_time(
        &mut self,
        target_beat: f64,
        at_time_us: i64,
        quantum: f64,
    ) -> Result<BeatAlignmentReport, LiveLinkError> {
        let valid_target = validate_beat(target_beat)?;
        let valid_quantum = validate_quantum(quantum)?;
        let current_beat = self.beat_at_time(at_time_us);
        let current_phase = normalize_phase(current_beat, valid_quantum);
        let target_phase = normalize_phase(valid_target, valid_quantum);

        let half_quantum = valid_quantum * 0.5;
        let mut delta = target_phase - current_phase;
        if delta > half_quantum {
            delta -= valid_quantum;
        } else if delta <= -half_quantum {
            delta += valid_quantum;
        }

        let (applied_beat, prevented_backward_jump) = if delta < 0.0 {
            (current_beat + delta + valid_quantum, true)
        } else {
            (current_beat + delta, false)
        };

        self.beat_origin = applied_beat;
        self.time_origin_us = at_time_us;

        Ok(BeatAlignmentReport {
            previous_beat: current_beat,
            applied_beat,
            phase_delta_beats: applied_beat - current_beat,
            prevented_backward_jump,
            forced: false,
        })
    }

    pub fn force_beat_at_time(
        &mut self,
        target_beat: f64,
        at_time_us: i64,
        quantum: f64,
    ) -> Result<BeatAlignmentReport, LiveLinkError> {
        let valid_target = validate_beat(target_beat)?;
        let _ = validate_quantum(quantum)?;
        let current_beat = self.beat_at_time(at_time_us);

        self.beat_origin = valid_target;
        self.time_origin_us = at_time_us;

        Ok(BeatAlignmentReport {
            previous_beat: current_beat,
            applied_beat: valid_target,
            phase_delta_beats: valid_target - current_beat,
            prevented_backward_jump: false,
            forced: true,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartStopState {
    pub is_playing: bool,
    pub time_us: i64,
    pub origin_peer_id: String,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportNegotiationResult {
    Accepted(StartStopState),
    IgnoredStale { active_state: StartStopState },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartStopSyncController {
    enabled: bool,
    state: StartStopState,
}

impl StartStopSyncController {
    pub fn new(
        enabled: bool,
        local_peer_id: &str,
        initial_time_us: i64,
    ) -> Result<Self, LiveLinkError> {
        let peer_id = validate_peer_id(local_peer_id)?;
        Ok(Self {
            enabled,
            state: StartStopState {
                is_playing: false,
                time_us: initial_time_us,
                origin_peer_id: peer_id,
                revision: 0,
            },
        })
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn state(&self) -> &StartStopState {
        &self.state
    }

    pub fn local_set_playing(
        &mut self,
        is_playing: bool,
        at_time_us: i64,
        local_peer_id: &str,
    ) -> Result<StartStopState, LiveLinkError> {
        let peer_id = validate_peer_id(local_peer_id)?;
        if at_time_us < self.state.time_us {
            return Err(LiveLinkError::StaleStateTimestamp {
                incoming_us: at_time_us,
                current_us: self.state.time_us,
            });
        }
        let next_revision = self.state.revision.saturating_add(1);
        let next_state = StartStopState {
            is_playing,
            time_us: at_time_us,
            origin_peer_id: peer_id,
            revision: next_revision,
        };
        self.state = next_state.clone();
        Ok(next_state)
    }

    pub fn negotiate_remote_state(
        &mut self,
        incoming: StartStopState,
    ) -> Result<TransportNegotiationResult, LiveLinkError> {
        if !self.enabled {
            return Err(LiveLinkError::StartStopSyncDisabled);
        }
        let normalized_peer = validate_peer_id(&incoming.origin_peer_id)?;
        let candidate = StartStopState {
            is_playing: incoming.is_playing,
            time_us: incoming.time_us,
            origin_peer_id: normalized_peer,
            revision: incoming.revision,
        };

        let wins = if candidate.time_us != self.state.time_us {
            candidate.time_us > self.state.time_us
        } else if candidate.revision != self.state.revision {
            candidate.revision > self.state.revision
        } else {
            candidate.origin_peer_id > self.state.origin_peer_id
        };

        if wins {
            self.state = candidate.clone();
            Ok(TransportNegotiationResult::Accepted(candidate))
        } else {
            Ok(TransportNegotiationResult::IgnoredStale {
                active_state: self.state.clone(),
            })
        }
    }

    pub fn apply_strict_remote_state(
        &mut self,
        incoming: StartStopState,
    ) -> Result<StartStopState, LiveLinkError> {
        if !self.enabled {
            return Err(LiveLinkError::StartStopSyncDisabled);
        }
        if incoming.time_us < self.state.time_us {
            return Err(LiveLinkError::StaleStateTimestamp {
                incoming_us: incoming.time_us,
                current_us: self.state.time_us,
            });
        }
        match self.negotiate_remote_state(incoming)? {
            TransportNegotiationResult::Accepted(state) => Ok(state),
            TransportNegotiationResult::IgnoredStale { active_state } => {
                Err(LiveLinkError::StaleStateTimestamp {
                    incoming_us: active_state.time_us,
                    current_us: self.state.time_us,
                })
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockDriftEstimate {
    pub raw_offset_us: i64,
    pub median_offset_us: f64,
    pub smoothed_offset_us: f64,
    pub sample_count: usize,
    pub drift_ppm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockDriftSmoother {
    window_size: usize,
    smoothing_alpha: f64,
    max_step_us: i64,
    samples: VecDeque<i64>,
    smoothed_offset_us: Option<f64>,
    last_local_time_us: Option<i64>,
    last_drift_ppm: f64,
}

impl ClockDriftSmoother {
    pub fn new(
        window_size: usize,
        smoothing_alpha: f64,
        max_step_us: i64,
    ) -> Result<Self, LiveLinkError> {
        if window_size == 0 || window_size > MAX_DRIFT_WINDOW_SIZE {
            return Err(LiveLinkError::InvalidWindowSize);
        }
        if !smoothing_alpha.is_finite() || smoothing_alpha <= 0.0 || smoothing_alpha > 1.0 {
            return Err(LiveLinkError::InvalidSmoothingAlpha);
        }
        if max_step_us <= 0 {
            return Err(LiveLinkError::InvalidMaxStepUs);
        }
        Ok(Self {
            window_size,
            smoothing_alpha,
            max_step_us,
            samples: VecDeque::with_capacity(window_size),
            smoothed_offset_us: None,
            last_local_time_us: None,
            last_drift_ppm: 0.0,
        })
    }

    pub fn record_sample(
        &mut self,
        local_time_us: i64,
        remote_time_us: i64,
    ) -> Result<ClockDriftEstimate, LiveLinkError> {
        let raw_offset_us = remote_time_us
            .checked_sub(local_time_us)
            .ok_or(LiveLinkError::InvalidClockOffset)?;

        if self.samples.len() == self.window_size {
            self.samples.pop_front();
        }
        self.samples.push_back(raw_offset_us);

        let median_offset_us = self.median_offset_us()?;
        let prev_smoothed = self.smoothed_offset_us;
        let next_smoothed = match prev_smoothed {
            None => median_offset_us,
            Some(prev) => {
                let raw_step = (median_offset_us - prev) * self.smoothing_alpha;
                let limit = self.max_step_us as f64;
                let clamped_step = raw_step.clamp(-limit, limit);
                prev + clamped_step
            }
        };

        let drift_ppm = match (prev_smoothed, self.last_local_time_us) {
            (Some(prev), Some(prev_local)) if local_time_us > prev_local => {
                let elapsed_us = (local_time_us as i128 - prev_local as i128) as f64;
                ((next_smoothed - prev) / elapsed_us) * 1_000_000.0
            }
            _ => 0.0,
        };

        self.smoothed_offset_us = Some(next_smoothed);
        self.last_local_time_us = Some(local_time_us);
        self.last_drift_ppm = drift_ppm;

        Ok(ClockDriftEstimate {
            raw_offset_us,
            median_offset_us,
            smoothed_offset_us: next_smoothed,
            sample_count: self.samples.len(),
            drift_ppm,
        })
    }

    pub fn median_offset_us(&self) -> Result<f64, LiveLinkError> {
        if self.samples.is_empty() {
            return Err(LiveLinkError::EmptySampleWindow);
        }
        let mut sorted: Vec<i64> = self.samples.iter().copied().collect();
        sorted.sort_unstable();
        let mid = sorted.len() / 2;
        if sorted.len() % 2 == 1 {
            Ok(sorted[mid] as f64)
        } else {
            Ok((sorted[mid - 1] as f64 + sorted[mid] as f64) * 0.5)
        }
    }

    pub fn smoothed_offset_us(&self) -> Option<f64> {
        self.smoothed_offset_us
    }

    pub fn last_drift_ppm(&self) -> f64 {
        self.last_drift_ppm
    }

    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }

    pub fn to_session_time(&self, local_time_us: i64) -> i64 {
        let offset = match self.smoothed_offset_us {
            Some(v) => v,
            None => 0.0,
        }
        .round() as i64;
        local_time_us.saturating_add(offset)
    }

    pub fn to_local_time(&self, session_time_us: i64) -> i64 {
        let offset = match self.smoothed_offset_us {
            Some(v) => v,
            None => 0.0,
        }
        .round() as i64;
        session_time_us.saturating_sub(offset)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkPeerStatus {
    Active,
    TimedOut,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkPeerRecord {
    pub peer_id: String,
    pub last_heartbeat_local_us: i64,
    pub last_reported_tempo_bpm: f64,
    pub last_reported_playing: bool,
    pub smoother: ClockDriftSmoother,
    pub status: LinkPeerStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiveLinkConfig {
    pub initial_tempo_bpm: f64,
    pub quantum: f64,
    pub peer_timeout_us: i64,
    pub drift_window_size: usize,
    pub smoothing_alpha: f64,
    pub max_step_us: i64,
    pub max_peers: usize,
    pub start_stop_sync_enabled: bool,
}

impl Default for LiveLinkConfig {
    fn default() -> Self {
        Self {
            initial_tempo_bpm: DEFAULT_TEMPO_BPM,
            quantum: DEFAULT_QUANTUM,
            peer_timeout_us: DEFAULT_PEER_TIMEOUT_US,
            drift_window_size: DEFAULT_DRIFT_WINDOW_SIZE,
            smoothing_alpha: DEFAULT_SMOOTHING_ALPHA,
            max_step_us: DEFAULT_MAX_STEP_US,
            max_peers: DEFAULT_MAX_PEERS,
            start_stop_sync_enabled: true,
        }
    }
}

impl LiveLinkConfig {
    pub fn validate(&self) -> Result<(), LiveLinkError> {
        let _ = validate_tempo(self.initial_tempo_bpm)?;
        let _ = validate_quantum(self.quantum)?;
        if self.peer_timeout_us <= 0 {
            return Err(LiveLinkError::InvalidTimeout);
        }
        if self.drift_window_size == 0 || self.drift_window_size > MAX_DRIFT_WINDOW_SIZE {
            return Err(LiveLinkError::InvalidWindowSize);
        }
        if !self.smoothing_alpha.is_finite()
            || self.smoothing_alpha <= 0.0
            || self.smoothing_alpha > 1.0
        {
            return Err(LiveLinkError::InvalidSmoothingAlpha);
        }
        if self.max_step_us <= 0 {
            return Err(LiveLinkError::InvalidMaxStepUs);
        }
        if self.max_peers == 0 {
            return Err(LiveLinkError::PeerLimitExceeded { max_peers: 0 });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkSessionSnapshot {
    pub local_time_us: i64,
    pub session_time_us: i64,
    pub smoothed_offset_us: i64,
    pub beat: f64,
    pub phase: f64,
    pub quantum: f64,
    pub tempo_bpm: f64,
    pub is_playing: bool,
    pub active_peer_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiveLinkSession {
    local_peer_id: String,
    config: LiveLinkConfig,
    timeline: LinkTimeline,
    start_stop: StartStopSyncController,
    peers: BTreeMap<String, LinkPeerRecord>,
}

impl LiveLinkSession {
    pub fn new(
        local_peer_id: &str,
        initial_time_us: i64,
        config: LiveLinkConfig,
    ) -> Result<Self, LiveLinkError> {
        config.validate()?;
        let peer_id = validate_peer_id(local_peer_id)?;
        let timeline = LinkTimeline::new(0.0, initial_time_us, config.initial_tempo_bpm)?;
        let start_stop = StartStopSyncController::new(
            config.start_stop_sync_enabled,
            &peer_id,
            initial_time_us,
        )?;
        Ok(Self {
            local_peer_id: peer_id,
            config,
            timeline,
            start_stop,
            peers: BTreeMap::new(),
        })
    }

    pub fn local_peer_id(&self) -> &str {
        &self.local_peer_id
    }

    pub fn config(&self) -> &LiveLinkConfig {
        &self.config
    }

    pub fn timeline(&self) -> &LinkTimeline {
        &self.timeline
    }

    pub fn timeline_mut(&mut self) -> &mut LinkTimeline {
        &mut self.timeline
    }

    pub fn start_stop(&self) -> &StartStopSyncController {
        &self.start_stop
    }

    pub fn start_stop_mut(&mut self) -> &mut StartStopSyncController {
        &mut self.start_stop
    }

    pub fn set_quantum(&mut self, quantum: f64) -> Result<(), LiveLinkError> {
        let valid_quantum = validate_quantum(quantum)?;
        self.config.quantum = valid_quantum;
        Ok(())
    }

    pub fn register_or_heartbeat_peer(
        &mut self,
        peer_id: &str,
        local_time_us: i64,
        remote_time_us: i64,
        peer_tempo_bpm: f64,
        peer_playing: bool,
    ) -> Result<ClockDriftEstimate, LiveLinkError> {
        let normalized_id = validate_peer_id(peer_id)?;
        let valid_tempo = validate_tempo(peer_tempo_bpm)?;

        if !self.peers.contains_key(&normalized_id) && self.peers.len() >= self.config.max_peers {
            return Err(LiveLinkError::PeerLimitExceeded {
                max_peers: self.config.max_peers,
            });
        }

        if let Some(existing) = self.peers.get_mut(&normalized_id) {
            let estimate = existing
                .smoother
                .record_sample(local_time_us, remote_time_us)?;
            existing.last_heartbeat_local_us = local_time_us;
            existing.last_reported_tempo_bpm = valid_tempo;
            existing.last_reported_playing = peer_playing;
            existing.status = LinkPeerStatus::Active;
            Ok(estimate)
        } else {
            let mut smoother = ClockDriftSmoother::new(
                self.config.drift_window_size,
                self.config.smoothing_alpha,
                self.config.max_step_us,
            )?;
            let estimate = smoother.record_sample(local_time_us, remote_time_us)?;
            let record = LinkPeerRecord {
                peer_id: normalized_id.clone(),
                last_heartbeat_local_us: local_time_us,
                last_reported_tempo_bpm: valid_tempo,
                last_reported_playing: peer_playing,
                smoother,
                status: LinkPeerStatus::Active,
            };
            self.peers.insert(normalized_id, record);
            Ok(estimate)
        }
    }

    pub fn peer(&self, peer_id: &str) -> Result<&LinkPeerRecord, LiveLinkError> {
        let normalized_id = validate_peer_id(peer_id)?;
        self.peers
            .get(&normalized_id)
            .ok_or(LiveLinkError::PeerNotFound {
                peer_id: normalized_id,
            })
    }

    pub fn prune_timed_out_peers(&mut self, now_local_us: i64) -> BTreeSet<String> {
        let mut timed_out = BTreeSet::new();
        for (peer_id, record) in &mut self.peers {
            let elapsed = now_local_us as i128 - record.last_heartbeat_local_us as i128;
            if elapsed > self.config.peer_timeout_us as i128 {
                record.status = LinkPeerStatus::TimedOut;
                timed_out.insert(peer_id.clone());
            }
        }
        for peer_id in &timed_out {
            self.peers.remove(peer_id);
        }
        timed_out
    }

    pub fn active_peer_ids(&self, now_local_us: i64) -> BTreeSet<String> {
        let mut active = BTreeSet::new();
        for (peer_id, record) in &self.peers {
            let elapsed = now_local_us as i128 - record.last_heartbeat_local_us as i128;
            if record.status == LinkPeerStatus::Active
                && elapsed <= self.config.peer_timeout_us as i128
            {
                active.insert(peer_id.clone());
            }
        }
        active
    }

    pub fn active_peer_count(&self, now_local_us: i64) -> usize {
        self.active_peer_ids(now_local_us).len()
    }

    pub fn session_clock_offset_us(&self, now_local_us: i64) -> i64 {
        let mut offsets: Vec<i64> = Vec::new();
        for record in self.peers.values() {
            let elapsed = now_local_us as i128 - record.last_heartbeat_local_us as i128;
            if record.status == LinkPeerStatus::Active
                && elapsed <= self.config.peer_timeout_us as i128
                && let Some(smoothed) = record.smoother.smoothed_offset_us()
            {
                offsets.push(smoothed.round() as i64);
            }
        }
        if offsets.is_empty() {
            return 0;
        }
        offsets.sort_unstable();
        let mid = offsets.len() / 2;
        if offsets.len() % 2 == 1 {
            offsets[mid]
        } else {
            ((offsets[mid - 1] as i128 + offsets[mid] as i128) / 2) as i64
        }
    }

    pub fn apply_remote_timeline_tempo(
        &mut self,
        peer_id: &str,
        new_tempo_bpm: f64,
        at_local_us: i64,
    ) -> Result<(), LiveLinkError> {
        let normalized_id = validate_peer_id(peer_id)?;
        if !self.peers.contains_key(&normalized_id) {
            return Err(LiveLinkError::PeerNotFound {
                peer_id: normalized_id,
            });
        }
        let session_time = at_local_us.saturating_add(self.session_clock_offset_us(at_local_us));
        self.timeline.set_tempo(new_tempo_bpm, session_time)?;
        if let Some(record) = self.peers.get_mut(&normalized_id) {
            record.last_reported_tempo_bpm = new_tempo_bpm;
        }
        Ok(())
    }

    pub fn capture_snapshot(
        &self,
        local_time_us: i64,
    ) -> Result<LinkSessionSnapshot, LiveLinkError> {
        let smoothed_offset_us = self.session_clock_offset_us(local_time_us);
        let session_time_us = local_time_us.saturating_add(smoothed_offset_us);
        let beat = self.timeline.beat_at_time(session_time_us);
        let phase = self
            .timeline
            .phase_at_time(session_time_us, self.config.quantum)?;
        Ok(LinkSessionSnapshot {
            local_time_us,
            session_time_us,
            smoothed_offset_us,
            beat,
            phase,
            quantum: self.config.quantum,
            tempo_bpm: self.timeline.tempo_bpm(),
            is_playing: self.start_stop.state().is_playing,
            active_peer_count: self.active_peer_count(local_time_us),
        })
    }
}

#[cfg(test)]
mod tests;
