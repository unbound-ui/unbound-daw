use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;
const MIN_QUANTUM: f64 = 1.0;
const MAX_QUANTUM: f64 = 64.0;
const MIN_HEARTBEAT_TTL_US: u64 = 250_000;
const MAX_HEARTBEAT_TTL_US: u64 = 30_000_000;
const MIN_FILTER_WINDOW: usize = 3;
const MAX_FILTER_WINDOW: usize = 31;
const MAX_PEERS_LIMIT: usize = 64;
const MAX_DIAGNOSTICS_HISTORY: usize = 128;
const MICROS_PER_MINUTE: f64 = 60_000_000.0;
const MICROS_PER_SECOND: f64 = 1_000_000.0;
const FLOAT_EPSILON: f64 = 1e-9;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PeerId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SessionId(pub u64);

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClockMicros(pub i64);

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PeerHealthState {
    Healthy,
    Degraded,
    Suspect,
    Expired,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SessionConnectivityMode {
    StandaloneIsland,
    SynchronizedMesh,
    IslandSelfHold,
    RejoiningSmooth,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StartStopState {
    Stopped,
    ArmedAtQuantum,
    Playing,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PhaseAlignmentPolicy {
    SmoothSlewCatchUp,
    QuantumBoundarySnap,
    ImmediatePhaseLock,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SessionMergeDecision {
    KeepLocalSession,
    AdoptRemoteSession,
    NoChangeSameSession,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LinkPeerSyncError {
    InvalidPeerId,
    InvalidSessionId,
    InvalidBpm { bpm: f64 },
    InvalidQuantum { quantum: f64 },
    InvalidHeartbeatTtl { ttl_us: u64 },
    InvalidFilterWindow { size: usize },
    InvalidSlewRate { rate_bpm_per_sec: f64 },
    InvalidRttLimit { max_rtt_us: u64 },
    InvalidConfigParameter(&'static str),
    NonMonotonicTimestamp { previous_us: i64, current_us: i64 },
    PeerCapacityExceeded { limit: usize },
    PeerNotFound(PeerId),
    SelfPeerForbidden { peer_id: PeerId },
    StartStopSyncDisabled,
    InvalidTimelineAnchor(&'static str),
}

impl fmt::Display for LinkPeerSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPeerId => write!(f, "节点标识无效，编号必须大于零"),
            Self::InvalidSessionId => write!(f, "会话标识无效，编号必须大于零"),
            Self::InvalidBpm { bpm } => write!(f, "节拍速度无效：{bpm:.3}"),
            Self::InvalidQuantum { quantum } => write!(f, "相位量子长度无效：{quantum:.3} 拍"),
            Self::InvalidHeartbeatTtl { ttl_us } => write!(f, "心跳生存期无效：{ttl_us} 微秒"),
            Self::InvalidFilterWindow { size } => write!(f, "中位数滤波窗口长度无效：{size}"),
            Self::InvalidSlewRate { rate_bpm_per_sec } => {
                write!(f, "平滑速度牵引斜率无效：{rate_bpm_per_sec:.3}")
            }
            Self::InvalidRttLimit { max_rtt_us } => {
                write!(f, "往返时延上限无效：{max_rtt_us} 微秒")
            }
            Self::InvalidConfigParameter(detail_zh) => write!(f, "同步配置无效：{detail_zh}"),
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => {
                write!(f, "单调时钟回退：{previous_us} -> {current_us} 微秒")
            }
            Self::PeerCapacityExceeded { limit } => write!(f, "对等节点数已达上限：{limit}"),
            Self::PeerNotFound(peer_id) => write!(f, "未找到对等节点 {}", peer_id.0),
            Self::SelfPeerForbidden { peer_id } => write!(f, "禁止注入本机节点 {}", peer_id.0),
            Self::StartStopSyncDisabled => write!(f, "启停同步未启用，已拒绝联机启停操作"),
            Self::InvalidTimelineAnchor(reason_zh) => write!(f, "时间线锚点非法：{reason_zh}"),
        }
    }
}

impl Error for LinkPeerSyncError {}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkSyncConfig {
    pub local_peer_id: PeerId,
    pub initial_session_id: SessionId,
    pub initial_bpm: f64,
    pub quantum_beats: f64,
    pub heartbeat_ttl_us: u64,
    pub suspect_ratio_permille: u16,
    pub rtt_filter_window: usize,
    pub max_acceptable_rtt_us: u64,
    pub max_bpm_slew_per_sec: f64,
    pub phase_correction_gain_bpm_per_beat: f64,
    pub max_phase_pull_bpm: f64,
    pub phase_deadband_beats: f64,
    pub hard_snap_threshold_beats: f64,
    pub phase_policy: PhaseAlignmentPolicy,
    pub start_stop_sync_enabled: bool,
    pub rejoin_smooth_window_us: u64,
    pub max_peers: usize,
}

impl LinkSyncConfig {
    pub fn default_for(local_peer_id: PeerId, initial_session_id: SessionId) -> Self {
        Self {
            local_peer_id,
            initial_session_id,
            initial_bpm: 120.0,
            quantum_beats: 4.0,
            heartbeat_ttl_us: 3_000_000,
            suspect_ratio_permille: 600,
            rtt_filter_window: 7,
            max_acceptable_rtt_us: 80_000,
            max_bpm_slew_per_sec: 12.0,
            phase_correction_gain_bpm_per_beat: 8.0,
            max_phase_pull_bpm: 10.0,
            phase_deadband_beats: 0.002,
            hard_snap_threshold_beats: 0.5,
            phase_policy: PhaseAlignmentPolicy::SmoothSlewCatchUp,
            start_stop_sync_enabled: true,
            rejoin_smooth_window_us: 2_000_000,
            max_peers: MAX_PEERS_LIMIT,
        }
    }

    pub fn validate(&self) -> Result<(), LinkPeerSyncError> {
        if self.local_peer_id.0 == 0 {
            return Err(LinkPeerSyncError::InvalidPeerId);
        }
        if self.initial_session_id.0 == 0 {
            return Err(LinkPeerSyncError::InvalidSessionId);
        }
        validate_bpm(self.initial_bpm)?;
        validate_quantum(self.quantum_beats)?;
        if !(MIN_HEARTBEAT_TTL_US..=MAX_HEARTBEAT_TTL_US).contains(&self.heartbeat_ttl_us) {
            return Err(LinkPeerSyncError::InvalidHeartbeatTtl {
                ttl_us: self.heartbeat_ttl_us,
            });
        }
        if !(MIN_FILTER_WINDOW..=MAX_FILTER_WINDOW).contains(&self.rtt_filter_window)
            || self.rtt_filter_window % 2 == 0
        {
            return Err(LinkPeerSyncError::InvalidFilterWindow {
                size: self.rtt_filter_window,
            });
        }
        if self.max_acceptable_rtt_us == 0 {
            return Err(LinkPeerSyncError::InvalidRttLimit {
                max_rtt_us: self.max_acceptable_rtt_us,
            });
        }
        if !self.max_bpm_slew_per_sec.is_finite() || self.max_bpm_slew_per_sec <= 0.0 {
            return Err(LinkPeerSyncError::InvalidSlewRate {
                rate_bpm_per_sec: self.max_bpm_slew_per_sec,
            });
        }
        let ok = (100..=950).contains(&self.suspect_ratio_permille)
            && self.phase_correction_gain_bpm_per_beat.is_finite()
            && self.phase_correction_gain_bpm_per_beat > 0.0
            && self.max_phase_pull_bpm.is_finite()
            && self.max_phase_pull_bpm > 0.0
            && self.phase_deadband_beats.is_finite()
            && self.phase_deadband_beats >= 0.0
            && self.hard_snap_threshold_beats.is_finite()
            && self.hard_snap_threshold_beats > self.phase_deadband_beats
            && self.rejoin_smooth_window_us > 0
            && (1..=MAX_PEERS_LIMIT).contains(&self.max_peers);
        if !ok {
            return Err(LinkPeerSyncError::InvalidConfigParameter(
                "相位增益、阈值、重连窗口或节点上限越界",
            ));
        }
        Ok(())
    }

    pub fn suspect_threshold_us(&self) -> u64 {
        (self
            .heartbeat_ttl_us
            .saturating_mul(u64::from(self.suspect_ratio_permille)))
            / 1000
    }
}

pub fn min_supported_bpm() -> f64 {
    MIN_BPM
}
pub fn max_supported_bpm() -> f64 {
    MAX_BPM
}
pub fn min_supported_quantum() -> f64 {
    MIN_QUANTUM
}
pub fn max_supported_quantum() -> f64 {
    MAX_QUANTUM
}

fn validate_bpm(bpm: f64) -> Result<(), LinkPeerSyncError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(LinkPeerSyncError::InvalidBpm { bpm });
    }
    Ok(())
}

fn validate_quantum(quantum: f64) -> Result<(), LinkPeerSyncError> {
    if !quantum.is_finite() || !(MIN_QUANTUM..=MAX_QUANTUM).contains(&quantum) {
        return Err(LinkPeerSyncError::InvalidQuantum { quantum });
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct BeatTimeline {
    pub tempo_bpm: f64,
    pub anchor_beat: f64,
    pub anchor_time_us: ClockMicros,
    pub revision: u64,
    pub author_peer_id: PeerId,
}

impl BeatTimeline {
    pub fn new(
        tempo_bpm: f64,
        anchor_beat: f64,
        anchor_time_us: ClockMicros,
        revision: u64,
        author_peer_id: PeerId,
    ) -> Result<Self, LinkPeerSyncError> {
        validate_bpm(tempo_bpm)?;
        if !anchor_beat.is_finite() {
            return Err(LinkPeerSyncError::InvalidTimelineAnchor(
                "锚点拍数必须为有限实数",
            ));
        }
        if author_peer_id.0 == 0 {
            return Err(LinkPeerSyncError::InvalidPeerId);
        }
        Ok(Self {
            tempo_bpm,
            anchor_beat,
            anchor_time_us,
            revision,
            author_peer_id,
        })
    }

    pub fn beat_at(&self, time_us: ClockMicros) -> f64 {
        self.anchor_beat
            + ((time_us.0 - self.anchor_time_us.0) as f64) * (self.tempo_bpm / MICROS_PER_MINUTE)
    }

    pub fn time_at_beat(&self, beat: f64) -> ClockMicros {
        let dt = ((beat - self.anchor_beat) * (MICROS_PER_MINUTE / self.tempo_bpm)).round() as i64;
        ClockMicros(self.anchor_time_us.0.saturating_add(dt))
    }

    pub fn phase_at(&self, time_us: ClockMicros, quantum: f64) -> Result<f64, LinkPeerSyncError> {
        validate_quantum(quantum)?;
        let rem = self.beat_at(time_us).rem_euclid(quantum);
        Ok(if (quantum - rem).abs() <= FLOAT_EPSILON {
            0.0
        } else {
            rem
        })
    }

    pub fn next_quantum_boundary_beat(
        &self,
        time_us: ClockMicros,
        quantum: f64,
    ) -> Result<f64, LinkPeerSyncError> {
        validate_quantum(quantum)?;
        let beat = self.beat_at(time_us);
        let phase = beat.rem_euclid(quantum);
        if phase <= FLOAT_EPSILON || (quantum - phase).abs() <= FLOAT_EPSILON {
            Ok((beat / quantum).round() * quantum)
        } else {
            Ok(beat + (quantum - phase))
        }
    }

    pub fn time_until_next_quantum_us(
        &self,
        time_us: ClockMicros,
        quantum: f64,
    ) -> Result<i64, LinkPeerSyncError> {
        let next_beat = self.next_quantum_boundary_beat(time_us, quantum)?;
        Ok(self
            .time_at_beat(next_beat)
            .0
            .saturating_sub(time_us.0)
            .max(0))
    }

    pub fn signed_phase_error_beats(
        &self,
        reference: &BeatTimeline,
        time_us: ClockMicros,
        quantum: f64,
    ) -> Result<f64, LinkPeerSyncError> {
        validate_quantum(quantum)?;
        let delta = reference.phase_at(time_us, quantum)? - self.phase_at(time_us, quantum)?;
        let half = quantum * 0.5;
        let shifted = (delta + half).rem_euclid(quantum) - half;
        Ok(if shifted.abs() <= FLOAT_EPSILON {
            0.0
        } else {
            shifted
        })
    }

    pub fn reanchor_with_bpm(
        &self,
        new_bpm: f64,
        at_time_us: ClockMicros,
        author: PeerId,
    ) -> Result<Self, LinkPeerSyncError> {
        Self::new(
            new_bpm,
            self.beat_at(at_time_us),
            at_time_us,
            self.revision.saturating_add(1),
            author,
        )
    }

    pub fn force_beat_at_time(
        &self,
        target_beat: f64,
        at_time_us: ClockMicros,
        author: PeerId,
    ) -> Result<Self, LinkPeerSyncError> {
        Self::new(
            self.tempo_bpm,
            target_beat,
            at_time_us,
            self.revision.saturating_add(1),
            author,
        )
    }

    pub fn shift_to_local_clock(&self, clock_offset_us: i64) -> Self {
        let mut shifted = self.clone();
        shifted.anchor_time_us = ClockMicros(self.anchor_time_us.0.saturating_add(clock_offset_us));
        shifted
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ClockProbeSample {
    pub rtt_us: u64,
    pub clock_offset_us: i64,
    pub observed_at_us: ClockMicros,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FilteredClockEstimate {
    pub median_rtt_us: u64,
    pub median_offset_us: i64,
    pub jitter_mad_us: u64,
    pub accepted_samples: usize,
    pub rejected_outliers: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockOffsetMedianFilter {
    window_size: usize,
    max_acceptable_rtt_us: u64,
    samples: VecDeque<ClockProbeSample>,
    rejected_outliers: u64,
}

impl ClockOffsetMedianFilter {
    pub fn new(window_size: usize, max_acceptable_rtt_us: u64) -> Result<Self, LinkPeerSyncError> {
        if !(MIN_FILTER_WINDOW..=MAX_FILTER_WINDOW).contains(&window_size) || window_size % 2 == 0 {
            return Err(LinkPeerSyncError::InvalidFilterWindow { size: window_size });
        }
        if max_acceptable_rtt_us == 0 {
            return Err(LinkPeerSyncError::InvalidRttLimit {
                max_rtt_us: max_acceptable_rtt_us,
            });
        }
        Ok(Self {
            window_size,
            max_acceptable_rtt_us,
            samples: VecDeque::with_capacity(window_size),
            rejected_outliers: 0,
        })
    }

    pub fn push_sample(&mut self, sample: ClockProbeSample) -> Result<bool, LinkPeerSyncError> {
        if sample.rtt_us > self.max_acceptable_rtt_us {
            self.rejected_outliers = self.rejected_outliers.saturating_add(1);
            return Ok(false);
        }
        if self.samples.len() == self.window_size {
            let _ = self.samples.pop_front();
        }
        self.samples.push_back(sample);
        Ok(true)
    }

    pub fn estimate(&self) -> Option<FilteredClockEstimate> {
        if self.samples.is_empty() {
            return None;
        }
        let mut rtts: Vec<u64> = self.samples.iter().map(|s| s.rtt_us).collect();
        let mut offsets: Vec<i64> = self.samples.iter().map(|s| s.clock_offset_us).collect();
        rtts.sort_unstable();
        offsets.sort_unstable();
        let median_rtt_us = median_u64(&rtts);
        let median_offset_us = median_i64(&offsets);
        let mut devs: Vec<u64> = offsets
            .iter()
            .map(|v| v.abs_diff(median_offset_us))
            .collect();
        devs.sort_unstable();
        Some(FilteredClockEstimate {
            median_rtt_us,
            median_offset_us,
            jitter_mad_us: median_u64(&devs),
            accepted_samples: self.samples.len(),
            rejected_outliers: self.rejected_outliers,
        })
    }

    pub fn rejected_outliers(&self) -> u64 {
        self.rejected_outliers
    }

    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }
}

fn median_u64(sorted: &[u64]) -> u64 {
    let m = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[m]
    } else {
        sorted[m - 1] + (sorted[m] - sorted[m - 1]) / 2
    }
}

fn median_i64(sorted: &[i64]) -> i64 {
    let m = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[m]
    } else {
        ((i128::from(sorted[m - 1]) + i128::from(sorted[m])) / 2) as i64
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PeerAnnouncement {
    pub peer_id: PeerId,
    pub session_id: SessionId,
    pub session_peer_count: usize,
    pub timeline: BeatTimeline,
    pub start_stop_state: StartStopState,
    pub start_stop_revision: u64,
    pub start_stop_target_beat: Option<f64>,
    pub rtt_us: u64,
    pub raw_clock_offset_us: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PeerEndpointState {
    pub peer_id: PeerId,
    pub session_id: SessionId,
    pub last_seen_us: ClockMicros,
    pub health: PeerHealthState,
    pub latest_remote_timeline: BeatTimeline,
    pub offset_filter: ClockOffsetMedianFilter,
    pub estimated_offset_us: i64,
    pub estimated_rtt_us: u64,
    pub estimated_jitter_us: u64,
}

impl PeerEndpointState {
    pub fn aligned_timeline_in_local_clock(&self) -> BeatTimeline {
        self.latest_remote_timeline
            .shift_to_local_clock(self.estimated_offset_us)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionMergeReport {
    pub decision: SessionMergeDecision,
    pub previous_session_id: SessionId,
    pub active_session_id: SessionId,
    pub winning_peer_id: PeerId,
    pub reason_zh: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StartStopTransport {
    pub state: StartStopState,
    pub revision: u64,
    pub last_changed_by: PeerId,
    pub armed_launch_beat: Option<f64>,
    pub last_change_time_us: ClockMicros,
}

impl StartStopTransport {
    pub fn stopped(local_peer_id: PeerId, start_time_us: ClockMicros) -> Self {
        Self {
            state: StartStopState::Stopped,
            revision: 0,
            last_changed_by: local_peer_id,
            armed_launch_beat: None,
            last_change_time_us: start_time_us,
        }
    }

    pub fn arm_start_at_next_quantum(
        &mut self,
        timeline: &BeatTimeline,
        quantum: f64,
        now_us: ClockMicros,
        author: PeerId,
    ) -> Result<f64, LinkPeerSyncError> {
        let target_beat = timeline.next_quantum_boundary_beat(now_us, quantum)?;
        self.state = StartStopState::ArmedAtQuantum;
        self.revision = self.revision.saturating_add(1);
        self.last_changed_by = author;
        self.armed_launch_beat = Some(target_beat);
        self.last_change_time_us = now_us;
        Ok(target_beat)
    }

    pub fn stop(&mut self, now_us: ClockMicros, author: PeerId) {
        self.state = StartStopState::Stopped;
        self.revision = self.revision.saturating_add(1);
        self.last_changed_by = author;
        self.armed_launch_beat = None;
        self.last_change_time_us = now_us;
    }

    pub fn advance_armed_launch(&mut self, current_beat: f64, now_us: ClockMicros) -> bool {
        if self.state == StartStopState::ArmedAtQuantum
            && let Some(launch_beat) = self.armed_launch_beat
            && current_beat + FLOAT_EPSILON >= launch_beat
        {
            self.state = StartStopState::Playing;
            self.last_change_time_us = now_us;
            return true;
        }
        false
    }

    pub fn merge_remote(
        &mut self,
        state: StartStopState,
        revision: u64,
        target_beat: Option<f64>,
        peer_id: PeerId,
        now_us: ClockMicros,
    ) -> bool {
        if revision > self.revision || (revision == self.revision && peer_id < self.last_changed_by)
        {
            self.state = state;
            self.revision = revision;
            self.last_changed_by = peer_id;
            self.armed_launch_beat = target_beat;
            self.last_change_time_us = now_us;
            return true;
        }
        false
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoStepResult {
    pub applied_bpm: f64,
    pub target_bpm: f64,
    pub phase_error_before_beats: f64,
    pub phase_error_after_beats: f64,
    pub slew_clamped: bool,
    pub hard_snapped: bool,
    pub connectivity_mode: SessionConnectivityMode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkDiagnosticEvent {
    pub timestamp_us: ClockMicros,
    pub severity: DiagnosticSeverity,
    pub code: &'static str,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkSessionSnapshot {
    pub local_peer_id: PeerId,
    pub active_session_id: SessionId,
    pub connectivity_mode: SessionConnectivityMode,
    pub active_peer_count: usize,
    pub suspect_peer_count: usize,
    pub degraded_peer_count: usize,
    pub local_bpm: f64,
    pub target_session_bpm: f64,
    pub quantum_beats: f64,
    pub current_beat: f64,
    pub current_phase_beats: f64,
    pub start_stop_state: StartStopState,
    pub armed_launch_beat: Option<f64>,
    pub cluster_median_rtt_us: Option<u64>,
    pub cluster_median_jitter_us: Option<u64>,
    pub island_hold_elapsed_us: u64,
    pub diagnostic_count: usize,
}

#[derive(Clone, Debug)]
pub struct LinkPeerSyncEngine {
    config: LinkSyncConfig,
    active_session_id: SessionId,
    connectivity_mode: SessionConnectivityMode,
    local_timeline: BeatTimeline,
    session_target_timeline: BeatTimeline,
    transport: StartStopTransport,
    peers: BTreeMap<PeerId, PeerEndpointState>,
    entered_island_at_us: Option<ClockMicros>,
    rejoin_started_at_us: Option<ClockMicros>,
    last_clock_us: ClockMicros,
    diagnostics: Vec<LinkDiagnosticEvent>,
}

impl LinkPeerSyncEngine {
    pub fn new(config: LinkSyncConfig, start_us: ClockMicros) -> Result<Self, LinkPeerSyncError> {
        config.validate()?;
        let tl = BeatTimeline::new(config.initial_bpm, 0.0, start_us, 1, config.local_peer_id)?;
        let mut engine = Self {
            active_session_id: config.initial_session_id,
            connectivity_mode: SessionConnectivityMode::StandaloneIsland,
            local_timeline: tl.clone(),
            session_target_timeline: tl,
            transport: StartStopTransport::stopped(config.local_peer_id, start_us),
            peers: BTreeMap::new(),
            entered_island_at_us: None,
            rejoin_started_at_us: None,
            last_clock_us: start_us,
            diagnostics: Vec::new(),
            config,
        };
        let msg = format!(
            "已初始化同步引擎，会话 {}，速度 {:.2}，量子 {:.1} 拍",
            engine.active_session_id.0, engine.config.initial_bpm, engine.config.quantum_beats
        );
        engine.log(start_us, DiagnosticSeverity::Info, "SESSION_INIT", msg);
        Ok(engine)
    }

    pub fn active_session_id(&self) -> SessionId {
        self.active_session_id
    }
    pub fn connectivity_mode(&self) -> SessionConnectivityMode {
        self.connectivity_mode
    }
    pub fn local_timeline(&self) -> &BeatTimeline {
        &self.local_timeline
    }
    pub fn target_timeline(&self) -> &BeatTimeline {
        &self.session_target_timeline
    }
    pub fn transport(&self) -> &StartStopTransport {
        &self.transport
    }
    pub fn diagnostics(&self) -> &[LinkDiagnosticEvent] {
        &self.diagnostics
    }
    pub fn peer_state(&self, peer_id: PeerId) -> Option<&PeerEndpointState> {
        self.peers.get(&peer_id)
    }

    pub fn active_peer_ids(&self) -> BTreeSet<PeerId> {
        self.peers
            .iter()
            .filter_map(|(id, st)| (st.health != PeerHealthState::Expired).then_some(*id))
            .collect()
    }

    pub fn ingest_peer_announcement(
        &mut self,
        ann: PeerAnnouncement,
        now_us: ClockMicros,
    ) -> Result<SessionMergeReport, LinkPeerSyncError> {
        self.check_monotonic_clock(now_us)?;
        if ann.peer_id.0 == 0 {
            return Err(LinkPeerSyncError::InvalidPeerId);
        }
        if ann.peer_id == self.config.local_peer_id {
            return Err(LinkPeerSyncError::SelfPeerForbidden {
                peer_id: ann.peer_id,
            });
        }
        if ann.session_id.0 == 0 {
            return Err(LinkPeerSyncError::InvalidSessionId);
        }
        validate_bpm(ann.timeline.tempo_bpm)?;

        if !self.peers.contains_key(&ann.peer_id) {
            if self.peers.len() >= self.config.max_peers {
                return Err(LinkPeerSyncError::PeerCapacityExceeded {
                    limit: self.config.max_peers,
                });
            }
            let filter = ClockOffsetMedianFilter::new(
                self.config.rtt_filter_window,
                self.config.max_acceptable_rtt_us,
            )?;
            self.peers.insert(
                ann.peer_id,
                PeerEndpointState {
                    peer_id: ann.peer_id,
                    session_id: ann.session_id,
                    last_seen_us: now_us,
                    health: PeerHealthState::Healthy,
                    latest_remote_timeline: ann.timeline.clone(),
                    offset_filter: filter,
                    estimated_offset_us: ann.raw_clock_offset_us,
                    estimated_rtt_us: ann.rtt_us,
                    estimated_jitter_us: 0,
                },
            );
            let msg = format!(
                "发现对等节点 {}，会话 {}，时延 {} 微秒",
                ann.peer_id.0, ann.session_id.0, ann.rtt_us
            );
            self.log(now_us, DiagnosticSeverity::Info, "PEER_DISCOVERED", msg);
        }

        let probe = ClockProbeSample {
            rtt_us: ann.rtt_us,
            clock_offset_us: ann.raw_clock_offset_us,
            observed_at_us: now_us,
        };
        let (accepted, aligned_remote) = match self.peers.get_mut(&ann.peer_id) {
            Some(peer) => {
                let ok = peer.offset_filter.push_sample(probe)?;
                peer.session_id = ann.session_id;
                peer.last_seen_us = now_us;
                peer.latest_remote_timeline = ann.timeline.clone();
                if let Some(est) = peer.offset_filter.estimate() {
                    peer.estimated_offset_us = est.median_offset_us;
                    peer.estimated_rtt_us = est.median_rtt_us;
                    peer.estimated_jitter_us = est.jitter_mad_us;
                    peer.health = if ok {
                        PeerHealthState::Healthy
                    } else {
                        PeerHealthState::Degraded
                    };
                } else {
                    peer.health = PeerHealthState::Degraded;
                }
                (ok, peer.aligned_timeline_in_local_clock())
            }
            None => return Err(LinkPeerSyncError::PeerNotFound(ann.peer_id)),
        };

        if !accepted {
            let msg = format!(
                "节点 {} 时延 {} 微秒超限，已由中位数滤波器剔除",
                ann.peer_id.0, ann.rtt_us
            );
            self.log(
                now_us,
                DiagnosticSeverity::Warning,
                "RTT_OUTLIER_REJECTED",
                msg,
            );
        }

        let report = self.arbitrate_session_merge(&ann, &aligned_remote, now_us);
        if self.config.start_stop_sync_enabled
            && ann.session_id == self.active_session_id
            && self.transport.merge_remote(
                ann.start_stop_state,
                ann.start_stop_revision,
                ann.start_stop_target_beat,
                ann.peer_id,
                now_us,
            )
        {
            let msg = format!(
                "同步节点 {} 启停状态，修订号 {}",
                ann.peer_id.0, ann.start_stop_revision
            );
            self.log(now_us, DiagnosticSeverity::Info, "START_STOP_SYNCED", msg);
        }
        self.transition_connectivity_on_peer_contact(now_us);
        Ok(report)
    }

    pub fn set_local_tempo(
        &mut self,
        bpm: f64,
        now_us: ClockMicros,
    ) -> Result<(), LinkPeerSyncError> {
        self.check_monotonic_clock(now_us)?;
        validate_bpm(bpm)?;
        self.session_target_timeline = self.session_target_timeline.reanchor_with_bpm(
            bpm,
            now_us,
            self.config.local_peer_id,
        )?;
        let msg = format!("本机更新目标速度至 {:.2} 每分钟拍数", bpm);
        self.log(
            now_us,
            DiagnosticSeverity::Info,
            "LOCAL_TEMPO_TARGET_UPDATED",
            msg,
        );
        Ok(())
    }

    pub fn set_quantum(
        &mut self,
        quantum: f64,
        now_us: ClockMicros,
    ) -> Result<(), LinkPeerSyncError> {
        self.check_monotonic_clock(now_us)?;
        validate_quantum(quantum)?;
        self.config.quantum_beats = quantum;
        let msg = format!("切换相位量子长度至 {:.1} 拍", quantum);
        self.log(now_us, DiagnosticSeverity::Info, "QUANTUM_UPDATED", msg);
        Ok(())
    }

    pub fn trigger_local_start(&mut self, now_us: ClockMicros) -> Result<f64, LinkPeerSyncError> {
        self.check_monotonic_clock(now_us)?;
        if !self.config.start_stop_sync_enabled {
            return Err(LinkPeerSyncError::StartStopSyncDisabled);
        }
        let target_beat = self.transport.arm_start_at_next_quantum(
            &self.local_timeline,
            self.config.quantum_beats,
            now_us,
            self.config.local_peer_id,
        )?;
        let msg = format!("预约在下一量子边界第 {:.2} 拍同步启动播放", target_beat);
        self.log(now_us, DiagnosticSeverity::Info, "LOCAL_START_ARMED", msg);
        Ok(target_beat)
    }

    pub fn trigger_local_stop(&mut self, now_us: ClockMicros) -> Result<(), LinkPeerSyncError> {
        self.check_monotonic_clock(now_us)?;
        if !self.config.start_stop_sync_enabled {
            return Err(LinkPeerSyncError::StartStopSyncDisabled);
        }
        self.transport.stop(now_us, self.config.local_peer_id);
        self.log(
            now_us,
            DiagnosticSeverity::Info,
            "LOCAL_STOP_TRIGGERED",
            "已触发联机同步停止指令",
        );
        Ok(())
    }

    pub fn evict_expired_peers(&mut self, now_us: ClockMicros) -> BTreeSet<PeerId> {
        let suspect_us = self.config.suspect_threshold_us();
        let ttl_us = self.config.heartbeat_ttl_us;
        let mut expired = BTreeSet::new();

        for (peer_id, peer) in &mut self.peers {
            let elapsed = now_us.0.saturating_sub(peer.last_seen_us.0).max(0) as u64;
            if elapsed >= ttl_us {
                peer.health = PeerHealthState::Expired;
                expired.insert(*peer_id);
            } else if elapsed >= suspect_us {
                peer.health = PeerHealthState::Suspect;
            }
        }
        for peer_id in &expired {
            self.peers.remove(peer_id);
            let msg = format!("对等节点 {} 心跳超时，已移出活跃会话", peer_id.0);
            self.log(
                now_us,
                DiagnosticSeverity::Warning,
                "PEER_HEARTBEAT_EXPIRED",
                msg,
            );
        }
        if self.peers.is_empty()
            && matches!(
                self.connectivity_mode,
                SessionConnectivityMode::SynchronizedMesh
                    | SessionConnectivityMode::RejoiningSmooth
            )
        {
            self.enter_island_self_hold(now_us);
        }
        expired
    }

    pub fn advance_clock(
        &mut self,
        now_us: ClockMicros,
    ) -> Result<TempoStepResult, LinkPeerSyncError> {
        self.check_monotonic_clock(now_us)?;
        let dt_us = now_us.0.saturating_sub(self.last_clock_us.0);
        self.last_clock_us = now_us;
        let _ = self.evict_expired_peers(now_us);

        let q = self.config.quantum_beats;
        let err_before = self.local_timeline.signed_phase_error_beats(
            &self.session_target_timeline,
            now_us,
            q,
        )?;
        let (mut hard_snapped, mut slew_clamped) = (false, false);

        if self.connectivity_mode == SessionConnectivityMode::IslandSelfHold {
            self.session_target_timeline = self.local_timeline.clone();
        } else if self.should_hard_snap(err_before, now_us, q)? {
            let target_beat = self.session_target_timeline.beat_at(now_us);
            self.local_timeline = self
                .local_timeline
                .force_beat_at_time(target_beat, now_us, self.config.local_peer_id)?
                .reanchor_with_bpm(
                    self.session_target_timeline.tempo_bpm,
                    now_us,
                    self.config.local_peer_id,
                )?;
            hard_snapped = true;
            let msg = format!(
                "相位偏差 {:.3} 拍超过硬对齐阈值，已执行相位锁定",
                err_before
            );
            self.log(
                now_us,
                DiagnosticSeverity::Warning,
                "PHASE_HARD_SNAPPED",
                msg,
            );
        } else {
            let phase_pull = if err_before.abs() <= self.config.phase_deadband_beats {
                0.0
            } else {
                (err_before * self.config.phase_correction_gain_bpm_per_beat).clamp(
                    -self.config.max_phase_pull_bpm,
                    self.config.max_phase_pull_bpm,
                )
            };
            let desired =
                (self.session_target_timeline.tempo_bpm + phase_pull).clamp(MIN_BPM, MAX_BPM);
            let cur = self.local_timeline.tempo_bpm;
            let max_step = self.effective_slew_rate_bpm_per_sec(now_us)
                * ((dt_us.max(0) as f64) / MICROS_PER_SECOND);
            let raw_delta = desired - cur;
            let delta = if raw_delta.abs() > max_step {
                slew_clamped = true;
                raw_delta.signum() * max_step
            } else {
                raw_delta
            };
            let next_bpm = (cur + delta).clamp(MIN_BPM, MAX_BPM);
            if (next_bpm - cur).abs() > FLOAT_EPSILON {
                self.local_timeline = self.local_timeline.reanchor_with_bpm(
                    next_bpm,
                    now_us,
                    self.config.local_peer_id,
                )?;
            }
        }

        let err_after = self.local_timeline.signed_phase_error_beats(
            &self.session_target_timeline,
            now_us,
            q,
        )?;
        self.update_rejoin_convergence(err_after, now_us);

        let beat_now = self.local_timeline.beat_at(now_us);
        if self.transport.advance_armed_launch(beat_now, now_us) {
            let msg = format!("抵达量子边界第 {:.2} 拍，同步播放正式启动", beat_now);
            self.log(
                now_us,
                DiagnosticSeverity::Info,
                "QUANTUM_PLAYBACK_STARTED",
                msg,
            );
        }

        Ok(TempoStepResult {
            applied_bpm: self.local_timeline.tempo_bpm,
            target_bpm: self.session_target_timeline.tempo_bpm,
            phase_error_before_beats: err_before,
            phase_error_after_beats: err_after,
            slew_clamped,
            hard_snapped,
            connectivity_mode: self.connectivity_mode,
        })
    }

    pub fn snapshot(&self, now_us: ClockMicros) -> Result<LinkSessionSnapshot, LinkPeerSyncError> {
        let (mut active, mut suspect, mut degraded) = (0usize, 0usize, 0usize);
        let (mut rtts, mut jitters) = (Vec::new(), Vec::new());
        for peer in self.peers.values() {
            if peer.health != PeerHealthState::Expired {
                active += 1;
                rtts.push(peer.estimated_rtt_us);
                jitters.push(peer.estimated_jitter_us);
                suspect += usize::from(peer.health == PeerHealthState::Suspect);
                degraded += usize::from(peer.health == PeerHealthState::Degraded);
            }
        }
        rtts.sort_unstable();
        jitters.sort_unstable();

        let island_hold_elapsed_us = match self.entered_island_at_us {
            Some(entered) if self.connectivity_mode == SessionConnectivityMode::IslandSelfHold => {
                now_us.0.saturating_sub(entered.0).max(0) as u64
            }
            _ => 0,
        };

        Ok(LinkSessionSnapshot {
            local_peer_id: self.config.local_peer_id,
            active_session_id: self.active_session_id,
            connectivity_mode: self.connectivity_mode,
            active_peer_count: active,
            suspect_peer_count: suspect,
            degraded_peer_count: degraded,
            local_bpm: self.local_timeline.tempo_bpm,
            target_session_bpm: self.session_target_timeline.tempo_bpm,
            quantum_beats: self.config.quantum_beats,
            current_beat: self.local_timeline.beat_at(now_us),
            current_phase_beats: self
                .local_timeline
                .phase_at(now_us, self.config.quantum_beats)?,
            start_stop_state: self.transport.state,
            armed_launch_beat: self.transport.armed_launch_beat,
            cluster_median_rtt_us: (!rtts.is_empty()).then(|| median_u64(&rtts)),
            cluster_median_jitter_us: (!jitters.is_empty()).then(|| median_u64(&jitters)),
            island_hold_elapsed_us,
            diagnostic_count: self.diagnostics.len(),
        })
    }

    fn should_hard_snap(
        &self,
        err_before: f64,
        now_us: ClockMicros,
        quantum: f64,
    ) -> Result<bool, LinkPeerSyncError> {
        if err_before.abs() <= self.config.hard_snap_threshold_beats {
            return Ok(false);
        }
        match self.config.phase_policy {
            PhaseAlignmentPolicy::SmoothSlewCatchUp => Ok(false),
            PhaseAlignmentPolicy::ImmediatePhaseLock => Ok(true),
            PhaseAlignmentPolicy::QuantumBoundarySnap => {
                let phase = self.local_timeline.phase_at(now_us, quantum)?;
                Ok(phase <= 0.05 || (quantum - phase) <= 0.05)
            }
        }
    }

    fn update_rejoin_convergence(&mut self, err_after: f64, now_us: ClockMicros) {
        if self.connectivity_mode != SessionConnectivityMode::RejoiningSmooth {
            return;
        }
        let elapsed = self
            .rejoin_started_at_us
            .map_or(self.config.rejoin_smooth_window_us, |s| {
                now_us.0.saturating_sub(s.0).max(0) as u64
            });
        let bpm_ok =
            (self.local_timeline.tempo_bpm - self.session_target_timeline.tempo_bpm).abs() <= 0.05;
        if elapsed >= self.config.rejoin_smooth_window_us
            || (err_after.abs() <= self.config.phase_deadband_beats && bpm_ok)
        {
            self.connectivity_mode = SessionConnectivityMode::SynchronizedMesh;
            self.rejoin_started_at_us = None;
            self.entered_island_at_us = None;
            self.log(
                now_us,
                DiagnosticSeverity::Info,
                "REJOIN_CONVERGED",
                "孤岛重连平滑牵引完成，已恢复多端同步",
            );
        }
    }

    fn arbitrate_session_merge(
        &mut self,
        ann: &PeerAnnouncement,
        aligned_remote: &BeatTimeline,
        now_us: ClockMicros,
    ) -> SessionMergeReport {
        let prev = self.active_session_id;
        let local_size = self.local_session_member_count();

        if ann.session_id == self.active_session_id {
            let remote_newer = aligned_remote.revision > self.session_target_timeline.revision
                || (aligned_remote.revision == self.session_target_timeline.revision
                    && ann.peer_id < self.session_target_timeline.author_peer_id);
            if remote_newer {
                self.session_target_timeline = aligned_remote.clone();
                let msg = format!(
                    "同会话节点 {} 更新时间线，速度 {:.2}，修订号 {}",
                    ann.peer_id.0, aligned_remote.tempo_bpm, aligned_remote.revision
                );
                self.log(now_us, DiagnosticSeverity::Info, "TIMELINE_UPDATED", msg);
            }
            return SessionMergeReport {
                decision: SessionMergeDecision::NoChangeSameSession,
                previous_session_id: prev,
                active_session_id: self.active_session_id,
                winning_peer_id: self.session_target_timeline.author_peer_id,
                reason_zh: String::from("远端节点属于同一会话，按修订号完成对齐"),
            };
        }

        let adopt_remote = if ann.session_peer_count != local_size {
            ann.session_peer_count > local_size
        } else if aligned_remote.revision != self.session_target_timeline.revision {
            aligned_remote.revision > self.session_target_timeline.revision
        } else {
            ann.session_id < self.active_session_id
        };

        let (decision, winning_peer_id, code, reason_zh) = if adopt_remote {
            self.active_session_id = ann.session_id;
            self.session_target_timeline = aligned_remote.clone();
            (
                SessionMergeDecision::AdoptRemoteSession,
                ann.peer_id,
                "SESSION_MERGED_REMOTE",
                format!(
                    "会话合并裁决采纳远端会话 {}（远端规模 {}，本机规模 {}）",
                    ann.session_id.0, ann.session_peer_count, local_size
                ),
            )
        } else {
            (
                SessionMergeDecision::KeepLocalSession,
                self.config.local_peer_id,
                "SESSION_KEPT_LOCAL",
                format!(
                    "会话合并裁决保留本机会话 {}（本机规模 {}，远端规模 {}）",
                    self.active_session_id.0, local_size, ann.session_peer_count
                ),
            )
        };
        self.log(now_us, DiagnosticSeverity::Info, code, reason_zh.clone());
        SessionMergeReport {
            decision,
            previous_session_id: prev,
            active_session_id: self.active_session_id,
            winning_peer_id,
            reason_zh,
        }
    }

    fn local_session_member_count(&self) -> usize {
        self.peers
            .values()
            .filter(|p| {
                p.session_id == self.active_session_id && p.health != PeerHealthState::Expired
            })
            .count()
            .saturating_add(1)
    }

    fn transition_connectivity_on_peer_contact(&mut self, now_us: ClockMicros) {
        if self.connectivity_mode == SessionConnectivityMode::StandaloneIsland {
            self.connectivity_mode = SessionConnectivityMode::SynchronizedMesh;
            let msg = format!("接入局域网同步网络，当前会话 {}", self.active_session_id.0);
            self.log(now_us, DiagnosticSeverity::Info, "MESH_JOINED", msg);
        } else if self.connectivity_mode == SessionConnectivityMode::IslandSelfHold {
            self.connectivity_mode = SessionConnectivityMode::RejoiningSmooth;
            self.rejoin_started_at_us = Some(now_us);
            self.log(
                now_us,
                DiagnosticSeverity::Info,
                "ISLAND_REJOIN_SMOOTH",
                "节点恢复在线，进入孤岛重连平滑牵引",
            );
        }
    }

    fn enter_island_self_hold(&mut self, now_us: ClockMicros) {
        self.connectivity_mode = SessionConnectivityMode::IslandSelfHold;
        self.entered_island_at_us = Some(now_us);
        self.session_target_timeline = self.local_timeline.clone();
        let msg = format!(
            "远端节点离线，启动孤岛自持保护，保持速度 {:.2} 稳定运行",
            self.local_timeline.tempo_bpm
        );
        self.log(
            now_us,
            DiagnosticSeverity::Critical,
            "ISLAND_SELF_HOLD_ACTIVE",
            msg,
        );
    }

    fn effective_slew_rate_bpm_per_sec(&self, now_us: ClockMicros) -> f64 {
        if self.connectivity_mode == SessionConnectivityMode::RejoiningSmooth {
            let elapsed = self
                .rejoin_started_at_us
                .map_or(0, |s| now_us.0.saturating_sub(s.0).max(0) as u64);
            if elapsed < self.config.rejoin_smooth_window_us {
                return (self.config.max_bpm_slew_per_sec * 0.5).max(0.5);
            }
        }
        self.config.max_bpm_slew_per_sec
    }

    fn check_monotonic_clock(&self, now_us: ClockMicros) -> Result<(), LinkPeerSyncError> {
        if now_us.0 < self.last_clock_us.0 {
            return Err(LinkPeerSyncError::NonMonotonicTimestamp {
                previous_us: self.last_clock_us.0,
                current_us: now_us.0,
            });
        }
        Ok(())
    }

    fn log(
        &mut self,
        timestamp_us: ClockMicros,
        severity: DiagnosticSeverity,
        code: &'static str,
        message_zh: impl Into<String>,
    ) {
        if self.diagnostics.len() >= MAX_DIAGNOSTICS_HISTORY {
            let _ = self.diagnostics.remove(0);
        }
        self.diagnostics.push(LinkDiagnosticEvent {
            timestamp_us,
            severity,
            code,
            message_zh: message_zh.into(),
        });
    }
}

#[cfg(test)]
mod tests;
