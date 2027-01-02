use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum LinkSyncError {
    InvalidTempo(f64),
    InvalidBeat(f64),
    InvalidQuantum(f64),
    InvalidTtlUs(i64),
    InvalidSlewDurationUs(i64),
    InvalidWindowSize(usize),
    InvalidClockMeasurement,
    EmptyPeerName,
    PeerNotFound(PeerId),
    EmptyNegotiationCandidates,
    InvalidLatencyOffset(i64),
}

impl fmt::Display for LinkSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTempo(bpm) => {
                write!(f, "非法拍速：{bpm}，合法范围为 20.0 至 999.0 拍每分钟")
            }
            Self::InvalidBeat(beat) => {
                write!(f, "非法拍数：{beat}，必须为有限浮点数")
            }
            Self::InvalidQuantum(quantum) => {
                write!(f, "非法量子长度：{quantum}，必须大于 0 且不超过 1024.0")
            }
            Self::InvalidTtlUs(ttl) => {
                write!(f, "非法心跳生存时长：{ttl} 微秒，必须大于 0")
            }
            Self::InvalidSlewDurationUs(duration) => {
                write!(f, "非法平滑过渡时长：{duration} 微秒，必须大于 0")
            }
            Self::InvalidWindowSize(size) => {
                write!(f, "非法时钟滤波窗口容量：{size}，必须介于 1 与 256 之间")
            }
            Self::InvalidClockMeasurement => {
                write!(f, "非法时钟往返测量样本：时间戳顺序异常或往返延迟为负")
            }
            Self::EmptyPeerName => {
                write!(f, "对等节点名称不能为空")
            }
            Self::PeerNotFound(peer_id) => {
                write!(f, "未找到指定对等节点：{}", peer_id.0)
            }
            Self::EmptyNegotiationCandidates => {
                write!(f, "拍速协商候选列表为空，无法计算目标拍速")
            }
            Self::InvalidLatencyOffset(offset) => {
                write!(
                    f,
                    "非法延迟补偿值：{offset} 微秒，绝对值不能超过 2000000 微秒"
                )
            }
        }
    }
}

impl std::error::Error for LinkSyncError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PeerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerStatus {
    Active,
    Stale,
    Expired,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineAnchor {
    beat: f64,
    time_us: i64,
    tempo_bpm: f64,
}

impl TimelineAnchor {
    pub fn new(beat: f64, time_us: i64, tempo_bpm: f64) -> Result<Self, LinkSyncError> {
        validate_beat(beat)?;
        validate_tempo(tempo_bpm)?;
        Ok(Self {
            beat,
            time_us,
            tempo_bpm,
        })
    }

    pub fn beat(&self) -> f64 {
        self.beat
    }

    pub fn time_us(&self) -> i64 {
        self.time_us
    }

    pub fn tempo_bpm(&self) -> f64 {
        self.tempo_bpm
    }

    pub fn beat_at_time(&self, query_time_us: i64) -> f64 {
        let delta_us = (query_time_us as i128) - (self.time_us as i128);
        let delta_beats = (delta_us as f64) * self.tempo_bpm / 60_000_000.0;
        self.beat + delta_beats
    }

    pub fn time_at_beat(&self, target_beat: f64) -> Result<i64, LinkSyncError> {
        validate_beat(target_beat)?;
        let delta_beats = target_beat - self.beat;
        let delta_us = (delta_beats * 60_000_000.0 / self.tempo_bpm).round();
        if !delta_us.is_finite() {
            return Err(LinkSyncError::InvalidBeat(target_beat));
        }
        let shifted = (self.time_us as i128) + (delta_us as i128);
        i64::try_from(shifted).map_err(|_| LinkSyncError::InvalidBeat(target_beat))
    }

    pub fn reanchor_tempo(
        &self,
        new_tempo_bpm: f64,
        at_time_us: i64,
    ) -> Result<Self, LinkSyncError> {
        validate_tempo(new_tempo_bpm)?;
        let current_beat = self.beat_at_time(at_time_us);
        Self::new(current_beat, at_time_us, new_tempo_bpm)
    }

    pub fn request_beat_at_time(
        &self,
        target_beat: f64,
        at_time_us: i64,
        grid: QuantumGrid,
    ) -> Result<Self, LinkSyncError> {
        validate_beat(target_beat)?;
        let current_beat = self.beat_at_time(at_time_us);
        let current_phase = grid.phase_at_beat(current_beat);
        let target_phase = grid.phase_at_beat(target_beat);
        let delta_phase = shortest_phase_delta(current_phase, target_phase, grid.quantum());
        let aligned_beat = current_beat + delta_phase;
        Self::new(aligned_beat, at_time_us, self.tempo_bpm)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuantumGrid {
    quantum: f64,
}

impl QuantumGrid {
    pub fn new(quantum: f64) -> Result<Self, LinkSyncError> {
        if !quantum.is_finite() || quantum <= 0.0 || quantum > 1024.0 {
            return Err(LinkSyncError::InvalidQuantum(quantum));
        }
        Ok(Self { quantum })
    }

    pub fn default_four_beats() -> Self {
        Self { quantum: 4.0 }
    }

    pub fn quantum(&self) -> f64 {
        self.quantum
    }

    pub fn phase_at_beat(&self, beat: f64) -> f64 {
        let raw = beat.rem_euclid(self.quantum);
        if raw >= self.quantum || raw.abs() < 1e-12 {
            0.0
        } else {
            raw
        }
    }

    pub fn phase_at_time(&self, timeline: &TimelineAnchor, time_us: i64) -> f64 {
        self.phase_at_beat(timeline.beat_at_time(time_us))
    }

    pub fn beats_until_next_boundary(&self, beat: f64, inclusive: bool) -> f64 {
        let phase = self.phase_at_beat(beat);
        if phase < 1e-9 {
            if inclusive { 0.0 } else { self.quantum }
        } else {
            self.quantum - phase
        }
    }

    pub fn next_boundary_beat(&self, beat: f64, inclusive: bool) -> f64 {
        beat + self.beats_until_next_boundary(beat, inclusive)
    }

    pub fn next_boundary_time_us(
        &self,
        timeline: &TimelineAnchor,
        from_time_us: i64,
        inclusive: bool,
    ) -> Result<(f64, i64), LinkSyncError> {
        let current_beat = timeline.beat_at_time(from_time_us);
        let boundary_beat = self.next_boundary_beat(current_beat, inclusive);
        let boundary_time_us = timeline.time_at_beat(boundary_beat)?;
        Ok((boundary_beat, boundary_time_us))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoNegotiationPolicy {
    LatestTimestampWins,
    LowestPeerIdWins,
    WeightedMedian,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoProposal {
    pub peer_id: PeerId,
    pub tempo_bpm: f64,
    pub updated_at_us: i64,
    pub weight: u32,
}

pub fn negotiate_tempo(
    proposals: &[TempoProposal],
    policy: TempoNegotiationPolicy,
) -> Result<f64, LinkSyncError> {
    if proposals.is_empty() {
        return Err(LinkSyncError::EmptyNegotiationCandidates);
    }
    for item in proposals {
        validate_tempo(item.tempo_bpm)?;
    }

    match policy {
        TempoNegotiationPolicy::LatestTimestampWins => {
            let mut best = proposals[0];
            for item in proposals.iter().skip(1) {
                if item.updated_at_us > best.updated_at_us
                    || (item.updated_at_us == best.updated_at_us && item.peer_id < best.peer_id)
                {
                    best = *item;
                }
            }
            Ok(best.tempo_bpm)
        }
        TempoNegotiationPolicy::LowestPeerIdWins => {
            let mut best = proposals[0];
            for item in proposals.iter().skip(1) {
                if item.peer_id < best.peer_id {
                    best = *item;
                }
            }
            Ok(best.tempo_bpm)
        }
        TempoNegotiationPolicy::WeightedMedian => {
            let mut pairs: Vec<(f64, u64)> = proposals
                .iter()
                .map(|p| (p.tempo_bpm, u64::from(p.weight.max(1))))
                .collect();
            pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
            let total_weight: u64 = pairs.iter().map(|(_, w)| *w).sum();
            let half = total_weight.div_ceil(2);
            let mut acc: u64 = 0;
            for (bpm, w) in pairs {
                acc = acc.saturating_add(w);
                if acc >= half {
                    return Ok(bpm);
                }
            }
            Err(LinkSyncError::EmptyNegotiationCandidates)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionTransitionPlan {
    start_time_us: i64,
    end_time_us: i64,
    start_beat: f64,
    target_timeline: TimelineAnchor,
    end_target_beat: f64,
    phase_correction_beats: f64,
    effective_slew_tempo_bpm: f64,
}

impl SessionTransitionPlan {
    pub fn plan_smooth_join(
        local_timeline: &TimelineAnchor,
        remote_timeline: &TimelineAnchor,
        join_time_us: i64,
        slew_duration_us: i64,
        grid: QuantumGrid,
    ) -> Result<Self, LinkSyncError> {
        if slew_duration_us <= 0 {
            return Err(LinkSyncError::InvalidSlewDurationUs(slew_duration_us));
        }
        let end_time_us = join_time_us
            .checked_add(slew_duration_us)
            .ok_or(LinkSyncError::InvalidSlewDurationUs(slew_duration_us))?;

        let start_beat = local_timeline.beat_at_time(join_time_us);
        let remote_at_join = remote_timeline.beat_at_time(join_time_us);
        let local_phase = grid.phase_at_beat(start_beat);
        let remote_phase = grid.phase_at_beat(remote_at_join);
        let phase_correction_beats =
            shortest_phase_delta(local_phase, remote_phase, grid.quantum());

        let remote_delta_during_slew =
            (slew_duration_us as f64) * remote_timeline.tempo_bpm() / 60_000_000.0;
        let mut required_advance = remote_delta_during_slew + phase_correction_beats;
        if required_advance <= 0.0 {
            required_advance += grid.quantum();
        }
        let end_target_beat = start_beat + required_advance;
        let effective_slew_tempo_bpm = required_advance * 60_000_000.0 / (slew_duration_us as f64);

        let aligned_remote =
            TimelineAnchor::new(end_target_beat, end_time_us, remote_timeline.tempo_bpm())?;

        Ok(Self {
            start_time_us: join_time_us,
            end_time_us,
            start_beat,
            target_timeline: aligned_remote,
            end_target_beat,
            phase_correction_beats,
            effective_slew_tempo_bpm,
        })
    }

    pub fn start_time_us(&self) -> i64 {
        self.start_time_us
    }

    pub fn end_time_us(&self) -> i64 {
        self.end_time_us
    }

    pub fn phase_correction_beats(&self) -> f64 {
        self.phase_correction_beats
    }

    pub fn effective_slew_tempo_bpm(&self) -> f64 {
        self.effective_slew_tempo_bpm
    }

    pub fn target_timeline(&self) -> &TimelineAnchor {
        &self.target_timeline
    }

    pub fn is_completed(&self, now_us: i64) -> bool {
        now_us >= self.end_time_us
    }

    pub fn sample_smooth_beat(&self, now_us: i64) -> f64 {
        if now_us <= self.start_time_us {
            return self.start_beat;
        }
        if now_us >= self.end_time_us {
            return self.target_timeline.beat_at_time(now_us);
        }
        let duration = (self.end_time_us - self.start_time_us) as f64;
        let progress = ((now_us - self.start_time_us) as f64) / duration;
        let eased = progress * progress * (3.0 - 2.0 * progress);
        let linear_weight = 0.5;
        let blend = linear_weight * progress + (1.0 - linear_weight) * eased;
        self.start_beat + (self.end_target_beat - self.start_beat) * blend
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartStopState {
    pub is_playing: bool,
    pub change_time_us: i64,
    pub origin_peer: PeerId,
    pub revision: u64,
}

impl StartStopState {
    pub fn new(is_playing: bool, change_time_us: i64, origin_peer: PeerId, revision: u64) -> Self {
        Self {
            is_playing,
            change_time_us,
            origin_peer,
            revision,
        }
    }

    pub fn supersedes(&self, other: &Self) -> bool {
        if self.change_time_us != other.change_time_us {
            return self.change_time_us > other.change_time_us;
        }
        if self.revision != other.revision {
            return self.revision > other.revision;
        }
        self.origin_peer > other.origin_peer
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatencyCompensationConfig {
    audio_output_latency_us: i64,
    jitter_safety_margin_us: i64,
    manual_offset_us: i64,
}

impl LatencyCompensationConfig {
    pub fn new(
        audio_output_latency_us: i64,
        jitter_safety_margin_us: i64,
        manual_offset_us: i64,
    ) -> Result<Self, LinkSyncError> {
        validate_latency_component(audio_output_latency_us)?;
        validate_latency_component(jitter_safety_margin_us)?;
        validate_latency_component(manual_offset_us)?;
        let total = audio_output_latency_us
            .saturating_add(jitter_safety_margin_us)
            .saturating_add(manual_offset_us);
        validate_latency_component(total)?;
        Ok(Self {
            audio_output_latency_us,
            jitter_safety_margin_us,
            manual_offset_us,
        })
    }

    pub fn zero() -> Self {
        Self {
            audio_output_latency_us: 0,
            jitter_safety_margin_us: 0,
            manual_offset_us: 0,
        }
    }

    pub fn total_compensation_us(&self) -> i64 {
        self.audio_output_latency_us + self.jitter_safety_margin_us + self.manual_offset_us
    }

    pub fn audible_time_from_host_us(&self, host_time_us: i64) -> i64 {
        host_time_us.saturating_add(self.total_compensation_us())
    }

    pub fn host_time_for_audible_us(&self, audible_time_us: i64) -> i64 {
        audible_time_us.saturating_sub(self.total_compensation_us())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScheduledStartAlignment {
    pub aligned_beat: f64,
    pub audible_time_us: i64,
    pub scheduled_host_time_us: i64,
    pub total_compensation_us: i64,
}

pub fn schedule_start_at_next_quantum(
    timeline: &TimelineAnchor,
    now_host_time_us: i64,
    grid: QuantumGrid,
    latency: LatencyCompensationConfig,
) -> Result<ScheduledStartAlignment, LinkSyncError> {
    let earliest_audible_us = latency.audible_time_from_host_us(now_host_time_us);
    let (aligned_beat, audible_time_us) =
        grid.next_boundary_time_us(timeline, earliest_audible_us, true)?;
    let scheduled_host_time_us = latency.host_time_for_audible_us(audible_time_us);
    Ok(ScheduledStartAlignment {
        aligned_beat,
        audible_time_us,
        scheduled_host_time_us,
        total_compensation_us: latency.total_compensation_us(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockMeasurement {
    pub local_send_us: i64,
    pub remote_recv_us: i64,
    pub remote_send_us: i64,
    pub local_recv_us: i64,
}

impl ClockMeasurement {
    pub fn rtt_us(&self) -> Result<i64, LinkSyncError> {
        if self.local_recv_us < self.local_send_us || self.remote_send_us < self.remote_recv_us {
            return Err(LinkSyncError::InvalidClockMeasurement);
        }
        let local_span = (self.local_recv_us as i128) - (self.local_send_us as i128);
        let remote_span = (self.remote_send_us as i128) - (self.remote_recv_us as i128);
        let rtt = local_span - remote_span;
        if rtt < 0 {
            return Err(LinkSyncError::InvalidClockMeasurement);
        }
        i64::try_from(rtt).map_err(|_| LinkSyncError::InvalidClockMeasurement)
    }

    pub fn raw_offset_us(&self) -> Result<i64, LinkSyncError> {
        let _ = self.rtt_us()?;
        let forward = (self.remote_recv_us as i128) - (self.local_send_us as i128);
        let backward = (self.remote_send_us as i128) - (self.local_recv_us as i128);
        let offset = (forward + backward) / 2;
        i64::try_from(offset).map_err(|_| LinkSyncError::InvalidClockMeasurement)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockEstimate {
    pub offset_us: i64,
    pub min_rtt_us: i64,
    pub jitter_us: f64,
    pub sample_count: usize,
    pub retained_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ClockSample {
    rtt_us: i64,
    offset_us: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockJitterFilter {
    max_window_size: usize,
    samples: VecDeque<ClockSample>,
}

impl ClockJitterFilter {
    pub fn new(max_window_size: usize) -> Result<Self, LinkSyncError> {
        if max_window_size == 0 || max_window_size > 256 {
            return Err(LinkSyncError::InvalidWindowSize(max_window_size));
        }
        Ok(Self {
            max_window_size,
            samples: VecDeque::with_capacity(max_window_size),
        })
    }

    pub fn push_measurement(
        &mut self,
        measurement: ClockMeasurement,
    ) -> Result<ClockEstimate, LinkSyncError> {
        let rtt_us = measurement.rtt_us()?;
        let offset_us = measurement.raw_offset_us()?;
        if self.samples.len() == self.max_window_size {
            let _ = self.samples.pop_front();
        }
        self.samples.push_back(ClockSample { rtt_us, offset_us });
        self.estimate()
            .ok_or(LinkSyncError::InvalidClockMeasurement)
    }

    pub fn estimate(&self) -> Option<ClockEstimate> {
        if self.samples.is_empty() {
            return None;
        }
        let mut by_rtt: Vec<ClockSample> = self.samples.iter().copied().collect();
        by_rtt.sort_by_key(|s| s.rtt_us);
        let min_rtt_us = by_rtt[0].rtt_us;
        let retain_len = if by_rtt.len() <= 2 {
            by_rtt.len()
        } else {
            (by_rtt.len() / 2).max(2)
        };
        let retained = &by_rtt[..retain_len];
        let mut offsets: Vec<i64> = retained.iter().map(|s| s.offset_us).collect();
        offsets.sort_unstable();
        let median_offset = if offsets.len() % 2 == 1 {
            offsets[offsets.len() / 2]
        } else {
            let mid = offsets.len() / 2;
            (((offsets[mid - 1] as i128) + (offsets[mid] as i128)) / 2) as i64
        };

        let mad_sum: f64 = offsets
            .iter()
            .map(|o| ((*o as i128) - (median_offset as i128)).abs() as f64)
            .sum();
        let jitter_us = mad_sum / (offsets.len() as f64);

        Some(ClockEstimate {
            offset_us: median_offset,
            min_rtt_us,
            jitter_us,
            sample_count: self.samples.len(),
            retained_count: retained.len(),
        })
    }

    pub fn remote_to_local_us(&self, remote_time_us: i64) -> Option<i64> {
        let est = self.estimate()?;
        Some(remote_time_us.saturating_sub(est.offset_us))
    }

    pub fn local_to_remote_us(&self, local_time_us: i64) -> Option<i64> {
        let est = self.estimate()?;
        Some(local_time_us.saturating_add(est.offset_us))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeerRecord {
    pub peer_id: PeerId,
    pub session_id: SessionId,
    pub name: String,
    pub last_heartbeat_us: i64,
    pub ttl_us: i64,
    pub timeline: TimelineAnchor,
    pub start_stop: StartStopState,
    pub clock_filter: ClockJitterFilter,
}

impl PeerRecord {
    pub fn status_at(&self, now_us: i64) -> PeerStatus {
        let elapsed = now_us.saturating_sub(self.last_heartbeat_us);
        if elapsed >= self.ttl_us {
            PeerStatus::Expired
        } else if elapsed * 2 >= self.ttl_us {
            PeerStatus::Stale
        } else {
            PeerStatus::Active
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionSnapshot {
    pub local_peer_id: PeerId,
    pub session_id: SessionId,
    pub active_peer_ids: BTreeSet<PeerId>,
    pub tempo_bpm: f64,
    pub current_beat: f64,
    pub current_phase: f64,
    pub is_playing: bool,
    pub start_stop_sync_enabled: bool,
    pub in_smooth_transition: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AbletonLinkSessionEngine {
    local_peer_id: PeerId,
    session_id: SessionId,
    timeline: TimelineAnchor,
    grid: QuantumGrid,
    start_stop_sync_enabled: bool,
    start_stop_state: StartStopState,
    latency: LatencyCompensationConfig,
    peers: BTreeMap<PeerId, PeerRecord>,
    active_transition: Option<SessionTransitionPlan>,
    clock_window_size: usize,
}

impl AbletonLinkSessionEngine {
    pub fn new(
        local_peer_id: PeerId,
        session_id: SessionId,
        initial_tempo_bpm: f64,
        init_time_us: i64,
        grid: QuantumGrid,
        latency: LatencyCompensationConfig,
        clock_window_size: usize,
    ) -> Result<Self, LinkSyncError> {
        let _ = ClockJitterFilter::new(clock_window_size)?;
        let timeline = TimelineAnchor::new(0.0, init_time_us, initial_tempo_bpm)?;
        let start_stop_state = StartStopState::new(false, init_time_us, local_peer_id, 0);
        Ok(Self {
            local_peer_id,
            session_id,
            timeline,
            grid,
            start_stop_sync_enabled: true,
            start_stop_state,
            latency,
            peers: BTreeMap::new(),
            active_transition: None,
            clock_window_size,
        })
    }

    pub fn set_start_stop_sync_enabled(&mut self, enabled: bool) {
        self.start_stop_sync_enabled = enabled;
    }

    pub fn set_latency_compensation(&mut self, latency: LatencyCompensationConfig) {
        self.latency = latency;
    }

    pub fn upsert_peer(
        &mut self,
        peer_id: PeerId,
        session_id: SessionId,
        name: &str,
        now_us: i64,
        ttl_us: i64,
        timeline: TimelineAnchor,
        start_stop: StartStopState,
    ) -> Result<(), LinkSyncError> {
        if name.trim().is_empty() {
            return Err(LinkSyncError::EmptyPeerName);
        }
        if ttl_us <= 0 {
            return Err(LinkSyncError::InvalidTtlUs(ttl_us));
        }
        if let Some(existing) = self.peers.get_mut(&peer_id) {
            existing.session_id = session_id;
            existing.name = name.to_string();
            existing.last_heartbeat_us = now_us;
            existing.ttl_us = ttl_us;
            existing.timeline = timeline;
            existing.start_stop = start_stop;
        } else {
            let clock_filter = ClockJitterFilter::new(self.clock_window_size)?;
            self.peers.insert(
                peer_id,
                PeerRecord {
                    peer_id,
                    session_id,
                    name: name.to_string(),
                    last_heartbeat_us: now_us,
                    ttl_us,
                    timeline,
                    start_stop,
                    clock_filter,
                },
            );
        }
        Ok(())
    }

    pub fn refresh_peer_heartbeat(
        &mut self,
        peer_id: PeerId,
        now_us: i64,
    ) -> Result<PeerStatus, LinkSyncError> {
        let record = self
            .peers
            .get_mut(&peer_id)
            .ok_or(LinkSyncError::PeerNotFound(peer_id))?;
        record.last_heartbeat_us = now_us;
        Ok(record.status_at(now_us))
    }

    pub fn prune_expired_peers(&mut self, now_us: i64) -> BTreeSet<PeerId> {
        let mut removed = BTreeSet::new();
        for (peer_id, record) in &self.peers {
            if record.status_at(now_us) == PeerStatus::Expired {
                removed.insert(*peer_id);
            }
        }
        for peer_id in &removed {
            let _ = self.peers.remove(peer_id);
        }
        removed
    }

    pub fn record_peer_clock_measurement(
        &mut self,
        peer_id: PeerId,
        measurement: ClockMeasurement,
    ) -> Result<ClockEstimate, LinkSyncError> {
        let record = self
            .peers
            .get_mut(&peer_id)
            .ok_or(LinkSyncError::PeerNotFound(peer_id))?;
        record.clock_filter.push_measurement(measurement)
    }

    pub fn peer_clock_estimate(
        &self,
        peer_id: PeerId,
    ) -> Result<Option<ClockEstimate>, LinkSyncError> {
        let record = self
            .peers
            .get(&peer_id)
            .ok_or(LinkSyncError::PeerNotFound(peer_id))?;
        Ok(record.clock_filter.estimate())
    }

    pub fn active_peer_ids(&self, now_us: i64) -> BTreeSet<PeerId> {
        self.peers
            .iter()
            .filter(|(_, record)| record.status_at(now_us) != PeerStatus::Expired)
            .map(|(peer_id, _)| *peer_id)
            .collect()
    }

    pub fn set_local_tempo(
        &mut self,
        new_tempo_bpm: f64,
        at_time_us: i64,
    ) -> Result<&TimelineAnchor, LinkSyncError> {
        self.finalize_transition_if_done(at_time_us);
        self.timeline = self.timeline.reanchor_tempo(new_tempo_bpm, at_time_us)?;
        Ok(&self.timeline)
    }

    pub fn join_peer_session(
        &mut self,
        peer_id: PeerId,
        join_time_us: i64,
        slew_duration_us: i64,
    ) -> Result<SessionTransitionPlan, LinkSyncError> {
        self.finalize_transition_if_done(join_time_us);
        let peer = self
            .peers
            .get(&peer_id)
            .ok_or(LinkSyncError::PeerNotFound(peer_id))?;
        let remote_time_us = match peer.clock_filter.local_to_remote_us(join_time_us) {
            Some(converted) => converted,
            None => join_time_us,
        };
        let remote_beat_now = peer.timeline.beat_at_time(remote_time_us);
        let mapped_remote =
            TimelineAnchor::new(remote_beat_now, join_time_us, peer.timeline.tempo_bpm())?;
        let plan = SessionTransitionPlan::plan_smooth_join(
            &self.timeline,
            &mapped_remote,
            join_time_us,
            slew_duration_us,
            self.grid,
        )?;
        self.session_id = peer.session_id;
        self.active_transition = Some(plan.clone());
        Ok(plan)
    }

    pub fn current_beat(&mut self, now_us: i64) -> f64 {
        self.finalize_transition_if_done(now_us);
        match &self.active_transition {
            Some(plan) => plan.sample_smooth_beat(now_us),
            None => self.timeline.beat_at_time(now_us),
        }
    }

    pub fn current_phase(&mut self, now_us: i64) -> f64 {
        let beat = self.current_beat(now_us);
        self.grid.phase_at_beat(beat)
    }

    pub fn set_local_playing(&mut self, is_playing: bool, at_time_us: i64) -> StartStopState {
        let next_revision = self.start_stop_state.revision.saturating_add(1);
        self.start_stop_state =
            StartStopState::new(is_playing, at_time_us, self.local_peer_id, next_revision);
        self.start_stop_state
    }

    pub fn apply_remote_start_stop(&mut self, remote_state: StartStopState) -> bool {
        if !self.start_stop_sync_enabled {
            return false;
        }
        if remote_state.supersedes(&self.start_stop_state) {
            self.start_stop_state = remote_state;
            true
        } else {
            false
        }
    }

    pub fn schedule_compensated_start(
        &mut self,
        now_host_time_us: i64,
    ) -> Result<ScheduledStartAlignment, LinkSyncError> {
        self.finalize_transition_if_done(now_host_time_us);
        let active_timeline = match &self.active_transition {
            Some(plan) => plan.target_timeline(),
            None => &self.timeline,
        };
        schedule_start_at_next_quantum(active_timeline, now_host_time_us, self.grid, self.latency)
    }

    pub fn snapshot(&mut self, now_us: i64) -> SessionSnapshot {
        let beat = self.current_beat(now_us);
        let phase = self.grid.phase_at_beat(beat);
        let active_peer_ids = self.active_peer_ids(now_us);
        let tempo_bpm = match &self.active_transition {
            Some(plan) => plan.effective_slew_tempo_bpm(),
            None => self.timeline.tempo_bpm(),
        };
        SessionSnapshot {
            local_peer_id: self.local_peer_id,
            session_id: self.session_id,
            active_peer_ids,
            tempo_bpm,
            current_beat: beat,
            current_phase: phase,
            is_playing: self.start_stop_state.is_playing,
            start_stop_sync_enabled: self.start_stop_sync_enabled,
            in_smooth_transition: self.active_transition.is_some(),
        }
    }

    fn finalize_transition_if_done(&mut self, now_us: i64) {
        if let Some(plan) = &self.active_transition {
            if plan.is_completed(now_us) {
                self.timeline = plan.target_timeline().clone();
                self.active_transition = None;
            }
        }
    }
}

fn validate_tempo(bpm: f64) -> Result<(), LinkSyncError> {
    if !bpm.is_finite() || !(20.0..=999.0).contains(&bpm) {
        return Err(LinkSyncError::InvalidTempo(bpm));
    }
    Ok(())
}

fn validate_beat(beat: f64) -> Result<(), LinkSyncError> {
    if !beat.is_finite() {
        return Err(LinkSyncError::InvalidBeat(beat));
    }
    Ok(())
}

fn validate_latency_component(offset_us: i64) -> Result<(), LinkSyncError> {
    if offset_us.abs() > 2_000_000 {
        return Err(LinkSyncError::InvalidLatencyOffset(offset_us));
    }
    Ok(())
}

fn shortest_phase_delta(from_phase: f64, to_phase: f64, quantum: f64) -> f64 {
    let mut delta = (to_phase - from_phase).rem_euclid(quantum);
    if delta > quantum * 0.5 {
        delta -= quantum;
    }
    delta
}

#[cfg(test)]
mod tests;
