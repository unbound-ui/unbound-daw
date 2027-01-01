use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;
const MIN_QUANTUM: f64 = 1.0;
const MAX_QUANTUM: f64 = 64.0;
const MICROSECONDS_PER_MINUTE: f64 = 60_000_000.0;
const DEFAULT_MAX_RTT_US: u64 = 120_000;
const DEFAULT_PEER_TIMEOUT_US: u64 = 5_000_000;
const DEFAULT_MAX_OFFSET_SAMPLES: usize = 16;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Debug, PartialEq)]
pub enum LinkPhaseQuantumError {
    InvalidPeerId(String),
    DuplicatePeerId(String),
    PeerNotFound(String),
    InvalidTempo(f64),
    InvalidQuantum(f64),
    InvalidTimestampOrder,
    RoundTripTimeout { rtt_us: u64, limit_us: u64 },
    InvalidWindowSize(usize),
    InvalidSlewConfig(&'static str),
    InvalidTriggerWindow(&'static str),
    TriggerAlreadyResolved(u64),
    TriggerNotFound(u64),
    InvalidDeltaTime(i64),
    NonFiniteValue(&'static str),
    JumpClampLimitExceeded { requested: f64, limit: f64 },
    EmptyOffsetSamples(String),
}

impl LinkPhaseQuantumError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidPeerId(_) => "节点标识无效或包含非法字符",
            Self::DuplicatePeerId(_) => "节点标识已存在，禁止重复注册",
            Self::PeerNotFound(_) => "未找到指定的同步节点",
            Self::InvalidTempo(_) => "速度值超出合法范围或非有限数值",
            Self::InvalidQuantum(_) => "量子周期超出合法范围或非有限数值",
            Self::InvalidTimestampOrder => "网络时间戳顺序非法，无法估算时钟偏移",
            Self::RoundTripTimeout { .. } => "网络往返延迟超过上限阈值，样本已被丢弃",
            Self::InvalidWindowSize(_) => "滑动窗口容量必须大于零",
            Self::InvalidSlewConfig(_) => "速度平滑追赶参数配置非法",
            Self::InvalidTriggerWindow(_) => "量化触发窗口参数配置非法",
            Self::TriggerAlreadyResolved(_) => "量化触发请求已处于终态，无法重复操作",
            Self::TriggerNotFound(_) => "未找到指定的量化触发请求",
            Self::InvalidDeltaTime(_) => "时间步进增量非法",
            Self::NonFiniteValue(_) => "检测到非有限浮点数值",
            Self::JumpClampLimitExceeded { .. } => "检测到异常跳变超过钳位阈值",
            Self::EmptyOffsetSamples(_) => "节点尚无可用的有效时钟偏移样本",
        }
    }
}

impl fmt::Display for LinkPhaseQuantumError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPeerId(id) => write!(f, "节点标识无效：{}", id),
            Self::DuplicatePeerId(id) => write!(f, "节点标识重复：{}", id),
            Self::PeerNotFound(id) => write!(f, "未找到同步节点：{}", id),
            Self::InvalidTempo(bpm) => write!(f, "速度值非法：{} BPM", bpm),
            Self::InvalidQuantum(quantum) => write!(f, "量子周期非法：{} 拍", quantum),
            Self::InvalidTimestampOrder => write!(f, "{}", self.message_zh()),
            Self::RoundTripTimeout { rtt_us, limit_us } => {
                write!(
                    f,
                    "往返延迟超限：当前 {} 微秒，上限 {} 微秒",
                    rtt_us, limit_us
                )
            }
            Self::InvalidWindowSize(size) => write!(f, "滑动窗口容量非法：{}", size),
            Self::InvalidSlewConfig(detail) => write!(f, "速度平滑追赶配置非法：{}", detail),
            Self::InvalidTriggerWindow(detail) => write!(f, "量化触发窗口配置非法：{}", detail),
            Self::TriggerAlreadyResolved(id) => write!(f, "触发请求 {} 已完成或已取消", id),
            Self::TriggerNotFound(id) => write!(f, "未找到触发请求：{}", id),
            Self::InvalidDeltaTime(delta_us) => write!(f, "时间步进增量非法：{} 微秒", delta_us),
            Self::NonFiniteValue(field) => write!(f, "字段存在非有限浮点数：{}", field),
            Self::JumpClampLimitExceeded { requested, limit } => {
                write!(f, "异常跳变超限：请求 {}，上限 {}", requested, limit)
            }
            Self::EmptyOffsetSamples(id) => write!(f, "节点 {} 暂无有效时钟偏移样本", id),
        }
    }
}

impl Error for LinkPhaseQuantumError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockFilterMode {
    Median,
    TrimmedMean,
    LowestRtt,
}

impl ClockFilterMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Median => "中位数滤波",
            Self::TrimmedMean => "截尾均值滤波",
            Self::LowestRtt => "最低延迟优先",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockExchangeSample {
    pub client_send_us: i64,
    pub peer_recv_us: i64,
    pub peer_send_us: i64,
    pub client_recv_us: i64,
}

impl ClockExchangeSample {
    pub fn evaluate(&self, max_rtt_us: u64) -> Result<ClockOffsetEstimate, LinkPhaseQuantumError> {
        if self.client_recv_us < self.client_send_us || self.peer_send_us < self.peer_recv_us {
            return Err(LinkPhaseQuantumError::InvalidTimestampOrder);
        }
        let client_span = self.client_recv_us.saturating_sub(self.client_send_us);
        let peer_hold = self.peer_send_us.saturating_sub(self.peer_recv_us);
        let rtt_i64 = client_span.saturating_sub(peer_hold).max(0);
        let rtt_us = rtt_i64 as u64;
        if rtt_us > max_rtt_us {
            return Err(LinkPhaseQuantumError::RoundTripTimeout {
                rtt_us,
                limit_us: max_rtt_us,
            });
        }
        let t1 = i128::from(self.client_send_us);
        let t2 = i128::from(self.peer_recv_us);
        let t3 = i128::from(self.peer_send_us);
        let t4 = i128::from(self.client_recv_us);
        let offset_i128 = ((t2 - t1) + (t3 - t4)) / 2;
        let offset_us = offset_i128.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
        Ok(ClockOffsetEstimate {
            offset_us,
            rtt_us,
            observed_at_us: self.client_recv_us,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockOffsetEstimate {
    pub offset_us: i64,
    pub rtt_us: u64,
    pub observed_at_us: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PeerClockState {
    pub peer_id: String,
    pub last_seen_us: i64,
    pub last_beat: f64,
    pub last_tempo_bpm: f64,
    pub last_quantum: f64,
    pub is_playing: bool,
    pub samples: Vec<ClockOffsetEstimate>,
    pub filtered_offset_us: i64,
    pub min_rtt_us: u64,
    pub rejected_samples: u64,
    pub anomaly_jumps: u64,
}

impl PeerClockState {
    fn new(peer_id: String, now_us: i64, tempo_bpm: f64, quantum: f64) -> Self {
        Self {
            peer_id,
            last_seen_us: now_us,
            last_beat: 0.0,
            last_tempo_bpm: tempo_bpm,
            last_quantum: quantum,
            is_playing: false,
            samples: Vec::new(),
            filtered_offset_us: 0,
            min_rtt_us: 0,
            rejected_samples: 0,
            anomaly_jumps: 0,
        }
    }

    pub fn is_stale(&self, now_us: i64, timeout_us: u64) -> bool {
        if now_us <= self.last_seen_us {
            return false;
        }
        (now_us.saturating_sub(self.last_seen_us) as u64) > timeout_us
    }

    pub fn to_local_time(&self, peer_time_us: i64) -> i64 {
        peer_time_us.saturating_sub(self.filtered_offset_us)
    }

    pub fn to_peer_time(&self, local_time_us: i64) -> i64 {
        local_time_us.saturating_add(self.filtered_offset_us)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimelineAnchor {
    pub tempo_bpm: f64,
    pub quantum: f64,
    pub origin_time_us: i64,
    pub origin_beat: f64,
    pub is_playing: bool,
}

impl TimelineAnchor {
    pub fn new(
        tempo_bpm: f64,
        quantum: f64,
        origin_time_us: i64,
        origin_beat: f64,
        is_playing: bool,
    ) -> Result<Self, LinkPhaseQuantumError> {
        validate_tempo(tempo_bpm)?;
        validate_quantum(quantum)?;
        if !origin_beat.is_finite() {
            return Err(LinkPhaseQuantumError::NonFiniteValue("起始节拍"));
        }
        Ok(Self {
            tempo_bpm,
            quantum,
            origin_time_us,
            origin_beat,
            is_playing,
        })
    }

    pub fn micros_per_beat(&self) -> f64 {
        MICROSECONDS_PER_MINUTE / self.tempo_bpm
    }

    pub fn beat_at_time(&self, time_us: i64) -> f64 {
        let delta_us = (time_us as f64) - (self.origin_time_us as f64);
        self.origin_beat + delta_us / self.micros_per_beat()
    }

    pub fn time_at_beat(&self, beat: f64) -> Result<i64, LinkPhaseQuantumError> {
        if !beat.is_finite() {
            return Err(LinkPhaseQuantumError::NonFiniteValue("目标节拍"));
        }
        let delta_beats = beat - self.origin_beat;
        let target_us = (self.origin_time_us as f64) + delta_beats * self.micros_per_beat();
        if !target_us.is_finite() {
            return Err(LinkPhaseQuantumError::NonFiniteValue("目标时间"));
        }
        let clamped = target_us.clamp(i64::MIN as f64, i64::MAX as f64);
        Ok(clamped.round() as i64)
    }

    pub fn phase_at_time(&self, time_us: i64, quantum: f64) -> Result<f64, LinkPhaseQuantumError> {
        validate_quantum(quantum)?;
        let beat = self.beat_at_time(time_us);
        Ok(wrap_phase(beat, quantum))
    }

    pub fn bar_index_at_time(&self, time_us: i64) -> i64 {
        let beat = self.beat_at_time(time_us);
        (beat / self.quantum).floor() as i64
    }

    pub fn set_tempo_preserving_beat(
        &mut self,
        new_tempo_bpm: f64,
        at_time_us: i64,
    ) -> Result<(), LinkPhaseQuantumError> {
        validate_tempo(new_tempo_bpm)?;
        let beat_now = self.beat_at_time(at_time_us);
        self.origin_time_us = at_time_us;
        self.origin_beat = beat_now;
        self.tempo_bpm = new_tempo_bpm;
        Ok(())
    }

    pub fn request_beat_at_time(
        &mut self,
        target_beat: f64,
        at_time_us: i64,
        quantum: f64,
    ) -> Result<f64, LinkPhaseQuantumError> {
        validate_quantum(quantum)?;
        if !target_beat.is_finite() {
            return Err(LinkPhaseQuantumError::NonFiniteValue("请求节拍"));
        }
        let current_beat = self.beat_at_time(at_time_us);
        let current_phase = wrap_phase(current_beat, quantum);
        let target_phase = wrap_phase(target_beat, quantum);
        let delta = shortest_phase_delta(current_phase, target_phase, quantum);
        let aligned_beat = current_beat + delta;
        self.origin_time_us = at_time_us;
        self.origin_beat = aligned_beat;
        self.quantum = quantum;
        Ok(aligned_beat)
    }

    pub fn force_beat_at_time(
        &mut self,
        beat: f64,
        at_time_us: i64,
        quantum: f64,
    ) -> Result<(), LinkPhaseQuantumError> {
        validate_quantum(quantum)?;
        if !beat.is_finite() {
            return Err(LinkPhaseQuantumError::NonFiniteValue("强制对齐节拍"));
        }
        self.origin_time_us = at_time_us;
        self.origin_beat = beat;
        self.quantum = quantum;
        Ok(())
    }

    pub fn request_beat_at_start_playing_time(
        &mut self,
        target_beat: f64,
        at_time_us: i64,
        quantum: f64,
    ) -> Result<f64, LinkPhaseQuantumError> {
        validate_quantum(quantum)?;
        if !target_beat.is_finite() {
            return Err(LinkPhaseQuantumError::NonFiniteValue("起播节拍"));
        }
        self.is_playing = true;
        self.request_beat_at_time(target_beat, at_time_us, quantum)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuantizeGrid {
    Beat1,
    HalfBar,
    Bar1,
    Bar2,
    Bar4,
    CustomBeats(u32),
}

impl QuantizeGrid {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Beat1 => "单拍对齐",
            Self::HalfBar => "半小节对齐",
            Self::Bar1 => "一小节对齐",
            Self::Bar2 => "两小节对齐",
            Self::Bar4 => "四小节对齐",
            Self::CustomBeats(_) => "自定义拍数对齐",
        }
    }

    pub fn grid_beats(self, quantum: f64) -> Result<f64, LinkPhaseQuantumError> {
        validate_quantum(quantum)?;
        let beats = match self {
            Self::Beat1 => 1.0,
            Self::HalfBar => (quantum * 0.5).max(0.5),
            Self::Bar1 => quantum,
            Self::Bar2 => quantum * 2.0,
            Self::Bar4 => quantum * 4.0,
            Self::CustomBeats(count) => {
                if count == 0 {
                    return Err(LinkPhaseQuantumError::InvalidTriggerWindow(
                        "自定义量化拍数不能为零",
                    ));
                }
                f64::from(count)
            }
        };
        Ok(beats)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TriggerAction {
    StartPlayback,
    StopPlayback,
    RestartBar,
    LaunchScene,
}

impl TriggerAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StartPlayback => "起播",
            Self::StopPlayback => "停止",
            Self::RestartBar => "重回小节首拍",
            Self::LaunchScene => "触发场景",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TriggerStatus {
    Armed,
    Fired,
    Missed,
    Cancelled,
}

impl TriggerStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Armed => "待触发",
            Self::Fired => "已触发",
            Self::Missed => "已错过窗口",
            Self::Cancelled => "已取消",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuantizedTriggerWindow {
    pub trigger_id: u64,
    pub action: TriggerAction,
    pub grid: QuantizeGrid,
    pub requested_at_us: i64,
    pub target_beat: f64,
    pub target_time_us: i64,
    pub early_tolerance_us: u64,
    pub late_tolerance_us: u64,
    pub status: TriggerStatus,
}

impl QuantizedTriggerWindow {
    pub fn evaluate_at(&mut self, now_us: i64) -> TriggerStatus {
        if self.status != TriggerStatus::Armed {
            return self.status;
        }
        let earliest = self
            .target_time_us
            .saturating_sub(self.early_tolerance_us as i64);
        let latest = self
            .target_time_us
            .saturating_add(self.late_tolerance_us as i64);
        if now_us < earliest {
            TriggerStatus::Armed
        } else if now_us <= latest {
            self.status = TriggerStatus::Fired;
            TriggerStatus::Fired
        } else {
            self.status = TriggerStatus::Missed;
            TriggerStatus::Missed
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoSlewConfig {
    pub max_bpm_rate_per_sec: f64,
    pub phase_deadzone_beats: f64,
    pub phase_catch_up_gain: f64,
    pub max_catch_up_bpm_offset: f64,
    pub max_single_tempo_jump_bpm: f64,
    pub max_single_phase_jump_beats: f64,
    pub hard_snap_phase_beats: f64,
}

impl TempoSlewConfig {
    pub fn default_live() -> Self {
        Self {
            max_bpm_rate_per_sec: 12.0,
            phase_deadzone_beats: 0.004,
            phase_catch_up_gain: 18.0,
            max_catch_up_bpm_offset: 6.0,
            max_single_tempo_jump_bpm: 24.0,
            max_single_phase_jump_beats: 1.5,
            hard_snap_phase_beats: 1.0,
        }
    }

    pub fn validate(&self) -> Result<(), LinkPhaseQuantumError> {
        let fields = [
            (self.max_bpm_rate_per_sec, "最大速率变化率"),
            (self.phase_deadzone_beats, "相位死区"),
            (self.phase_catch_up_gain, "相位追赶增益"),
            (self.max_catch_up_bpm_offset, "最大追赶偏置"),
            (self.max_single_tempo_jump_bpm, "单步最大速度跳变"),
            (self.max_single_phase_jump_beats, "单步最大相位跳变"),
            (self.hard_snap_phase_beats, "硬对齐相位阈值"),
        ];
        for (value, label) in fields {
            if !value.is_finite() {
                return Err(LinkPhaseQuantumError::NonFiniteValue(label));
            }
        }
        if self.max_bpm_rate_per_sec <= 0.0 {
            return Err(LinkPhaseQuantumError::InvalidSlewConfig(
                "最大速率变化率必须大于零",
            ));
        }
        if self.phase_deadzone_beats < 0.0 {
            return Err(LinkPhaseQuantumError::InvalidSlewConfig(
                "相位死区不能为负数",
            ));
        }
        if self.phase_catch_up_gain < 0.0 {
            return Err(LinkPhaseQuantumError::InvalidSlewConfig(
                "相位追赶增益不能为负数",
            ));
        }
        if self.max_catch_up_bpm_offset < 0.0 {
            return Err(LinkPhaseQuantumError::InvalidSlewConfig(
                "最大追赶偏置不能为负数",
            ));
        }
        if self.max_single_tempo_jump_bpm <= 0.0 {
            return Err(LinkPhaseQuantumError::InvalidSlewConfig(
                "单步最大速度跳变必须大于零",
            ));
        }
        if self.max_single_phase_jump_beats <= 0.0 {
            return Err(LinkPhaseQuantumError::InvalidSlewConfig(
                "单步最大相位跳变必须大于零",
            ));
        }
        if self.hard_snap_phase_beats <= self.phase_deadzone_beats {
            return Err(LinkPhaseQuantumError::InvalidSlewConfig(
                "硬对齐相位阈值必须大于相位死区",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncConvergenceMode {
    Locked,
    SmoothSlew,
    JumpClamped,
    HardSnap,
}

impl SyncConvergenceMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Locked => "相位已锁定",
            Self::SmoothSlew => "平滑追赶中",
            Self::JumpClamped => "异常跳变已钳位",
            Self::HardSnap => "大偏差硬对齐",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlewStepResult {
    pub next_tempo_bpm: f64,
    pub applied_phase_delta: f64,
    pub effective_catch_up_offset_bpm: f64,
    pub tempo_clamped: bool,
    pub phase_clamped: bool,
    pub mode: SyncConvergenceMode,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkSessionSnapshot {
    pub now_us: i64,
    pub tempo_bpm: f64,
    pub quantum: f64,
    pub beat: f64,
    pub phase: f64,
    pub bar_index: i64,
    pub is_playing: bool,
    pub active_peer_count: usize,
    pub armed_trigger_count: usize,
    pub total_anomaly_clamps: u64,
    pub digest_fnv1a64: u64,
}

#[derive(Clone, Debug)]
pub struct LinkPhaseQuantumSession {
    anchor: TimelineAnchor,
    slew_config: TempoSlewConfig,
    filter_mode: ClockFilterMode,
    max_rtt_us: u64,
    peer_timeout_us: u64,
    max_offset_samples: usize,
    peers: BTreeMap<String, PeerClockState>,
    triggers: BTreeMap<u64, QuantizedTriggerWindow>,
    next_trigger_id: u64,
    total_anomaly_clamps: u64,
}

impl LinkPhaseQuantumSession {
    pub fn new(
        tempo_bpm: f64,
        quantum: f64,
        now_us: i64,
        slew_config: TempoSlewConfig,
        filter_mode: ClockFilterMode,
    ) -> Result<Self, LinkPhaseQuantumError> {
        let anchor = TimelineAnchor::new(tempo_bpm, quantum, now_us, 0.0, false)?;
        slew_config.validate()?;
        Ok(Self {
            anchor,
            slew_config,
            filter_mode,
            max_rtt_us: DEFAULT_MAX_RTT_US,
            peer_timeout_us: DEFAULT_PEER_TIMEOUT_US,
            max_offset_samples: DEFAULT_MAX_OFFSET_SAMPLES,
            peers: BTreeMap::new(),
            triggers: BTreeMap::new(),
            next_trigger_id: 1,
            total_anomaly_clamps: 0,
        })
    }

    pub fn set_network_limits(
        &mut self,
        max_rtt_us: u64,
        peer_timeout_us: u64,
        max_offset_samples: usize,
    ) -> Result<(), LinkPhaseQuantumError> {
        if max_offset_samples == 0 {
            return Err(LinkPhaseQuantumError::InvalidWindowSize(max_offset_samples));
        }
        self.max_rtt_us = max_rtt_us;
        self.peer_timeout_us = peer_timeout_us;
        self.max_offset_samples = max_offset_samples;
        Ok(())
    }

    pub fn anchor(&self) -> TimelineAnchor {
        self.anchor
    }

    pub fn filter_mode(&self) -> ClockFilterMode {
        self.filter_mode
    }

    pub fn register_peer(
        &mut self,
        peer_id: &str,
        now_us: i64,
    ) -> Result<(), LinkPhaseQuantumError> {
        validate_peer_id(peer_id)?;
        if self.peers.contains_key(peer_id) {
            return Err(LinkPhaseQuantumError::DuplicatePeerId(peer_id.to_string()));
        }
        let state = PeerClockState::new(
            peer_id.to_string(),
            now_us,
            self.anchor.tempo_bpm,
            self.anchor.quantum,
        );
        self.peers.insert(peer_id.to_string(), state);
        Ok(())
    }

    pub fn peer_state(&self, peer_id: &str) -> Option<&PeerClockState> {
        self.peers.get(peer_id)
    }

    pub fn peer_ids(&self) -> BTreeSet<String> {
        self.peers.keys().cloned().collect()
    }

    pub fn record_clock_sample(
        &mut self,
        peer_id: &str,
        sample: ClockExchangeSample,
    ) -> Result<ClockOffsetEstimate, LinkPhaseQuantumError> {
        let max_rtt_us = self.max_rtt_us;
        let max_samples = self.max_offset_samples;
        let filter_mode = self.filter_mode;
        let peer = self
            .peers
            .get_mut(peer_id)
            .ok_or_else(|| LinkPhaseQuantumError::PeerNotFound(peer_id.to_string()))?;
        let estimate = match sample.evaluate(max_rtt_us) {
            Ok(est) => est,
            Err(err) => {
                peer.rejected_samples = peer.rejected_samples.saturating_add(1);
                return Err(err);
            }
        };
        peer.samples.push(estimate);
        if peer.samples.len() > max_samples {
            let overflow = peer.samples.len() - max_samples;
            peer.samples.drain(0..overflow);
        }
        peer.last_seen_us = peer.last_seen_us.max(estimate.observed_at_us);
        peer.filtered_offset_us = compute_filtered_offset(&peer.samples, filter_mode)?;
        peer.min_rtt_us = peer.samples.iter().map(|s| s.rtt_us).min().unwrap_or(0);
        Ok(estimate)
    }

    pub fn update_peer_timeline(
        &mut self,
        peer_id: &str,
        peer_time_us: i64,
        peer_beat: f64,
        peer_tempo_bpm: f64,
        peer_quantum: f64,
        is_playing: bool,
    ) -> Result<f64, LinkPhaseQuantumError> {
        validate_quantum(peer_quantum)?;
        if !peer_beat.is_finite() {
            return Err(LinkPhaseQuantumError::NonFiniteValue("远端节拍"));
        }
        let max_tempo_jump = self.slew_config.max_single_tempo_jump_bpm;
        let max_phase_jump = self.slew_config.max_single_phase_jump_beats;
        let local_beat_now = self.anchor.beat_at_time(peer_time_us);
        let peer = self
            .peers
            .get_mut(peer_id)
            .ok_or_else(|| LinkPhaseQuantumError::PeerNotFound(peer_id.to_string()))?;
        let clamped_tempo = clamp_tempo(peer_tempo_bpm)?;
        let tempo_delta = (clamped_tempo - peer.last_tempo_bpm).abs();
        let mut final_tempo = clamped_tempo;
        let mut jumped = false;
        if !peer.samples.is_empty() && tempo_delta > max_tempo_jump {
            let dir = if clamped_tempo > peer.last_tempo_bpm {
                1.0
            } else {
                -1.0
            };
            final_tempo = (peer.last_tempo_bpm + dir * max_tempo_jump).clamp(MIN_BPM, MAX_BPM);
            jumped = true;
        }
        let local_phase = wrap_phase(local_beat_now, peer_quantum);
        let peer_phase = wrap_phase(peer_beat, peer_quantum);
        let phase_delta = shortest_phase_delta(local_phase, peer_phase, peer_quantum);
        if phase_delta.abs() > max_phase_jump {
            jumped = true;
        }
        if jumped {
            peer.anomaly_jumps = peer.anomaly_jumps.saturating_add(1);
            self.total_anomaly_clamps = self.total_anomaly_clamps.saturating_add(1);
        }
        peer.last_seen_us = peer.last_seen_us.max(peer.to_local_time(peer_time_us));
        peer.last_beat = peer_beat;
        peer.last_tempo_bpm = final_tempo;
        peer.last_quantum = peer_quantum;
        peer.is_playing = is_playing;
        Ok(final_tempo)
    }

    pub fn prune_stale_peers(&mut self, now_us: i64) -> Vec<String> {
        let timeout_us = self.peer_timeout_us;
        let stale: Vec<String> = self
            .peers
            .iter()
            .filter(|(_, state)| state.is_stale(now_us, timeout_us))
            .map(|(id, _)| id.clone())
            .collect();
        for id in &stale {
            self.peers.remove(id);
        }
        stale
    }

    pub fn consensus_tempo_bpm(&self) -> f64 {
        let mut tempos = Vec::with_capacity(self.peers.len() + 1);
        tempos.push(self.anchor.tempo_bpm);
        for peer in self.peers.values() {
            tempos.push(peer.last_tempo_bpm);
        }
        tempos.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        median_sorted(&tempos)
    }

    pub fn apply_tempo_and_phase_slew(
        &mut self,
        target_tempo_bpm: f64,
        raw_phase_error_beats: f64,
        dt_us: i64,
        now_us: i64,
    ) -> Result<SlewStepResult, LinkPhaseQuantumError> {
        validate_tempo(target_tempo_bpm)?;
        if !raw_phase_error_beats.is_finite() {
            return Err(LinkPhaseQuantumError::NonFiniteValue("相位偏差"));
        }
        if dt_us <= 0 {
            return Err(LinkPhaseQuantumError::InvalidDeltaTime(dt_us));
        }
        let cfg = self.slew_config;
        let dt_sec = (dt_us as f64) / 1_000_000.0;
        let current_tempo = self.anchor.tempo_bpm;
        let raw_tempo_diff = target_tempo_bpm - current_tempo;
        let mut tempo_clamped = false;
        let mut bounded_diff = raw_tempo_diff;
        if bounded_diff.abs() > cfg.max_single_tempo_jump_bpm {
            bounded_diff = bounded_diff.signum() * cfg.max_single_tempo_jump_bpm;
            tempo_clamped = true;
        }
        let max_rate_step = cfg.max_bpm_rate_per_sec * dt_sec;
        if bounded_diff.abs() > max_rate_step {
            bounded_diff = bounded_diff.signum() * max_rate_step;
            tempo_clamped = true;
        }

        let mut phase_clamped = false;
        let mut effective_phase_err = raw_phase_error_beats;
        if effective_phase_err.abs() > cfg.max_single_phase_jump_beats {
            effective_phase_err = effective_phase_err.signum() * cfg.max_single_phase_jump_beats;
            phase_clamped = true;
        }

        let mut mode = SyncConvergenceMode::Locked;
        let mut catch_up_offset = 0.0;
        let mut applied_phase_delta = 0.0;
        let abs_err = effective_phase_err.abs();

        if phase_clamped {
            mode = SyncConvergenceMode::JumpClamped;
            self.total_anomaly_clamps = self.total_anomaly_clamps.saturating_add(1);
            catch_up_offset = (effective_phase_err * cfg.phase_catch_up_gain)
                .clamp(-cfg.max_catch_up_bpm_offset, cfg.max_catch_up_bpm_offset);
        } else if abs_err >= cfg.hard_snap_phase_beats {
            mode = SyncConvergenceMode::HardSnap;
            let beat_now = self.anchor.beat_at_time(now_us);
            self.anchor.force_beat_at_time(
                beat_now + effective_phase_err,
                now_us,
                self.anchor.quantum,
            )?;
            applied_phase_delta = effective_phase_err;
        } else if abs_err > cfg.phase_deadzone_beats {
            mode = SyncConvergenceMode::SmoothSlew;
            catch_up_offset = (effective_phase_err * cfg.phase_catch_up_gain)
                .clamp(-cfg.max_catch_up_bpm_offset, cfg.max_catch_up_bpm_offset);
        }

        if tempo_clamped && mode == SyncConvergenceMode::Locked {
            mode = SyncConvergenceMode::JumpClamped;
            self.total_anomaly_clamps = self.total_anomaly_clamps.saturating_add(1);
        } else if tempo_clamped && mode == SyncConvergenceMode::SmoothSlew {
            self.total_anomaly_clamps = self.total_anomaly_clamps.saturating_add(1);
        }

        let next_tempo = (current_tempo + bounded_diff + catch_up_offset).clamp(MIN_BPM, MAX_BPM);
        self.anchor.set_tempo_preserving_beat(next_tempo, now_us)?;

        Ok(SlewStepResult {
            next_tempo_bpm: next_tempo,
            applied_phase_delta,
            effective_catch_up_offset_bpm: catch_up_offset,
            tempo_clamped,
            phase_clamped,
            mode,
        })
    }

    pub fn schedule_quantized_trigger(
        &mut self,
        action: TriggerAction,
        grid: QuantizeGrid,
        now_us: i64,
        early_tolerance_us: u64,
        late_tolerance_us: u64,
    ) -> Result<QuantizedTriggerWindow, LinkPhaseQuantumError> {
        let grid_beats = grid.grid_beats(self.anchor.quantum)?;
        if early_tolerance_us > 500_000 || late_tolerance_us > 500_000 {
            return Err(LinkPhaseQuantumError::InvalidTriggerWindow(
                "触发容差不能超过 500000 微秒",
            ));
        }
        let current_beat = self.anchor.beat_at_time(now_us);
        let next_beat = next_quantized_beat(current_beat, grid_beats);
        let target_time_us = self.anchor.time_at_beat(next_beat)?;
        let trigger_id = self.next_trigger_id;
        self.next_trigger_id = self.next_trigger_id.saturating_add(1);
        let window = QuantizedTriggerWindow {
            trigger_id,
            action,
            grid,
            requested_at_us: now_us,
            target_beat: next_beat,
            target_time_us,
            early_tolerance_us,
            late_tolerance_us,
            status: TriggerStatus::Armed,
        };
        self.triggers.insert(trigger_id, window);
        Ok(window)
    }

    pub fn cancel_trigger(&mut self, trigger_id: u64) -> Result<(), LinkPhaseQuantumError> {
        let window = self
            .triggers
            .get_mut(&trigger_id)
            .ok_or(LinkPhaseQuantumError::TriggerNotFound(trigger_id))?;
        if window.status != TriggerStatus::Armed {
            return Err(LinkPhaseQuantumError::TriggerAlreadyResolved(trigger_id));
        }
        window.status = TriggerStatus::Cancelled;
        Ok(())
    }

    pub fn poll_triggers(&mut self, now_us: i64) -> Vec<QuantizedTriggerWindow> {
        let mut fired = Vec::new();
        for window in self.triggers.values_mut() {
            let prev = window.status;
            let next = window.evaluate_at(now_us);
            if prev == TriggerStatus::Armed && next == TriggerStatus::Fired {
                match window.action {
                    TriggerAction::StartPlayback => {
                        self.anchor.is_playing = true;
                    }
                    TriggerAction::StopPlayback => {
                        self.anchor.is_playing = false;
                    }
                    TriggerAction::RestartBar => {
                        self.anchor.is_playing = true;
                        let _ = self
                            .anchor
                            .force_beat_at_time(0.0, now_us, self.anchor.quantum);
                    }
                    TriggerAction::LaunchScene => {}
                }
                fired.push(*window);
            }
        }
        fired
    }

    pub fn trigger_window(&self, trigger_id: u64) -> Option<QuantizedTriggerWindow> {
        self.triggers.get(&trigger_id).copied()
    }

    pub fn snapshot(&self, now_us: i64) -> LinkSessionSnapshot {
        let beat = self.anchor.beat_at_time(now_us);
        let phase = wrap_phase(beat, self.anchor.quantum);
        let bar_index = (beat / self.anchor.quantum).floor() as i64;
        let armed_trigger_count = self
            .triggers
            .values()
            .filter(|w| w.status == TriggerStatus::Armed)
            .count();
        let digest_fnv1a64 = self.compute_digest(now_us, beat, phase, bar_index);
        LinkSessionSnapshot {
            now_us,
            tempo_bpm: self.anchor.tempo_bpm,
            quantum: self.anchor.quantum,
            beat,
            phase,
            bar_index,
            is_playing: self.anchor.is_playing,
            active_peer_count: self.peers.len(),
            armed_trigger_count,
            total_anomaly_clamps: self.total_anomaly_clamps,
            digest_fnv1a64,
        }
    }

    fn compute_digest(&self, now_us: i64, beat: f64, phase: f64, bar_index: i64) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        fnv_mix_i64(&mut h, now_us);
        fnv_mix_f64(&mut h, self.anchor.tempo_bpm);
        fnv_mix_f64(&mut h, self.anchor.quantum);
        fnv_mix_f64(&mut h, beat);
        fnv_mix_f64(&mut h, phase);
        fnv_mix_i64(&mut h, bar_index);
        fnv_mix_u64(&mut h, u64::from(self.anchor.is_playing));
        fnv_mix_u64(&mut h, self.total_anomaly_clamps);
        for (id, peer) in &self.peers {
            fnv_mix_bytes(&mut h, id.as_bytes());
            fnv_mix_i64(&mut h, peer.filtered_offset_us);
            fnv_mix_f64(&mut h, peer.last_tempo_bpm);
            fnv_mix_u64(&mut h, peer.anomaly_jumps);
        }
        for (id, window) in &self.triggers {
            fnv_mix_u64(&mut h, *id);
            fnv_mix_u64(&mut h, window.status as u64);
            fnv_mix_i64(&mut h, window.target_time_us);
        }
        h
    }
}

pub fn wrap_phase(value: f64, quantum: f64) -> f64 {
    if !value.is_finite() || !quantum.is_finite() || quantum <= 0.0 {
        return 0.0;
    }
    let m = value % quantum;
    if m < 0.0 {
        let wrapped = m + quantum;
        if wrapped >= quantum { 0.0 } else { wrapped }
    } else {
        m
    }
}

pub fn shortest_phase_delta(current_phase: f64, target_phase: f64, quantum: f64) -> f64 {
    let curr = wrap_phase(current_phase, quantum);
    let targ = wrap_phase(target_phase, quantum);
    let mut delta = targ - curr;
    let half = quantum * 0.5;
    if delta >= half {
        delta -= quantum;
    } else if delta < -half {
        delta += quantum;
    }
    delta
}

pub fn next_quantized_beat(current_beat: f64, grid_beats: f64) -> f64 {
    if !current_beat.is_finite() || !grid_beats.is_finite() || grid_beats <= 0.0 {
        return 0.0;
    }
    let epsilon = 1e-9;
    let steps = (current_beat / grid_beats).floor();
    let candidate = steps * grid_beats;
    if (current_beat - candidate).abs() <= epsilon {
        candidate
    } else {
        (steps + 1.0) * grid_beats
    }
}

fn validate_peer_id(peer_id: &str) -> Result<(), LinkPhaseQuantumError> {
    if peer_id.is_empty() || peer_id.len() > 64 {
        return Err(LinkPhaseQuantumError::InvalidPeerId(peer_id.to_string()));
    }
    if !peer_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
    {
        return Err(LinkPhaseQuantumError::InvalidPeerId(peer_id.to_string()));
    }
    Ok(())
}

fn validate_tempo(tempo_bpm: f64) -> Result<(), LinkPhaseQuantumError> {
    if !tempo_bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&tempo_bpm) {
        return Err(LinkPhaseQuantumError::InvalidTempo(tempo_bpm));
    }
    Ok(())
}

fn clamp_tempo(tempo_bpm: f64) -> Result<f64, LinkPhaseQuantumError> {
    if !tempo_bpm.is_finite() {
        return Err(LinkPhaseQuantumError::InvalidTempo(tempo_bpm));
    }
    Ok(tempo_bpm.clamp(MIN_BPM, MAX_BPM))
}

fn validate_quantum(quantum: f64) -> Result<(), LinkPhaseQuantumError> {
    if !quantum.is_finite() || !(MIN_QUANTUM..=MAX_QUANTUM).contains(&quantum) {
        return Err(LinkPhaseQuantumError::InvalidQuantum(quantum));
    }
    Ok(())
}

fn compute_filtered_offset(
    samples: &[ClockOffsetEstimate],
    mode: ClockFilterMode,
) -> Result<i64, LinkPhaseQuantumError> {
    if samples.is_empty() {
        return Err(LinkPhaseQuantumError::EmptyOffsetSamples(String::new()));
    }
    match mode {
        ClockFilterMode::LowestRtt => {
            let best = samples
                .iter()
                .min_by_key(|s| s.rtt_us)
                .map(|s| s.offset_us)
                .unwrap_or(0);
            Ok(best)
        }
        ClockFilterMode::Median => {
            let mut offsets: Vec<i64> = samples.iter().map(|s| s.offset_us).collect();
            offsets.sort_unstable();
            let mid = offsets.len() / 2;
            if offsets.len() % 2 == 1 {
                Ok(offsets[mid])
            } else {
                let sum = i128::from(offsets[mid - 1]) + i128::from(offsets[mid]);
                Ok((sum / 2) as i64)
            }
        }
        ClockFilterMode::TrimmedMean => {
            let mut offsets: Vec<i64> = samples.iter().map(|s| s.offset_us).collect();
            offsets.sort_unstable();
            let trim = if offsets.len() >= 6 {
                offsets.len() / 6
            } else {
                0
            };
            let slice = &offsets[trim..offsets.len() - trim];
            if slice.is_empty() {
                return Ok(offsets[offsets.len() / 2]);
            }
            let sum: i128 = slice.iter().map(|v| i128::from(*v)).sum();
            Ok((sum / (slice.len() as i128)) as i64)
        }
    }
}

fn median_sorted(sorted: &[f64]) -> f64 {
    if sorted.is_empty() {
        return 120.0;
    }
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        (sorted[mid - 1] + sorted[mid]) * 0.5
    }
}

fn fnv_mix_bytes(hash: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *hash ^= u64::from(*b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv_mix_u64(hash: &mut u64, value: u64) {
    fnv_mix_bytes(hash, &value.to_le_bytes());
}

fn fnv_mix_i64(hash: &mut u64, value: i64) {
    fnv_mix_bytes(hash, &value.to_le_bytes());
}

fn fnv_mix_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv_mix_bytes(hash, &normalized.to_bits().to_le_bytes());
}

#[cfg(test)]
mod tests;
