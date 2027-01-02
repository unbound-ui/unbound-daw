use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(1099511628211);
    }
    hash
}

fn fnv1a_init() -> u64 {
    14695981039346656037
}

fn positive_mod(value: f64, modulus: f64) -> f64 {
    let rem = value % modulus;
    if rem < 0.0 {
        rem + modulus
    } else if rem >= modulus {
        rem - modulus
    } else {
        rem
    }
}

fn canonical_f64_bits(value: f64) -> u64 {
    if value == 0.0 {
        0.0_f64.to_bits()
    } else {
        value.to_bits()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum LinkSyncError {
    EmptyIdentifier {
        field: String,
    },
    IdentifierTooLong {
        field: String,
        len: usize,
        max_len: usize,
    },
    InvalidBpm {
        bpm: String,
        min_bpm: f64,
        max_bpm: f64,
    },
    InvalidBpmRange {
        min_bpm: f64,
        max_bpm: f64,
    },
    InvalidQuantum {
        quantum: String,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidRttConfig {
        reason: String,
    },
    InvalidTimestampOrder {
        t1_us: i64,
        t2_us: i64,
        t3_us: i64,
        t4_us: i64,
    },
    InvalidRttSample {
        rtt_us: i64,
    },
    InvalidStartStopPolicy {
        reason: String,
    },
    PeerAlreadyExists {
        peer_id: String,
    },
    PeerNotFound {
        peer_id: String,
    },
    PeerCapacityExceeded {
        max_peers: usize,
    },
    SelfPeerMismatch {
        peer_id: String,
    },
    SequenceRegression {
        peer_id: String,
        last_seq: u64,
        received_seq: u64,
    },
    SessionMismatch {
        expected: String,
        actual: String,
    },
    InvalidAuditCapacity {
        max_entries: usize,
    },
    InvalidBeatValue {
        beat: String,
    },
}

impl fmt::Display for LinkSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识符字段 {field} 不能为空")
            }
            Self::IdentifierTooLong {
                field,
                len,
                max_len,
            } => {
                write!(f, "标识符字段 {field} 长度 {len} 超过上限 {max_len}")
            }
            Self::InvalidBpm {
                bpm,
                min_bpm,
                max_bpm,
            } => {
                write!(
                    f,
                    "速度值 {bpm} BPM 无效，合法范围为 {min_bpm:.2} 至 {max_bpm:.2} BPM"
                )
            }
            Self::InvalidBpmRange { min_bpm, max_bpm } => {
                write!(
                    f,
                    "速度区间配置无效：下限 {min_bpm:.2} BPM，上限 {max_bpm:.2} BPM"
                )
            }
            Self::InvalidQuantum { quantum } => {
                write!(
                    f,
                    "节拍量子值 {quantum} 无效，必须为有限值且位于 1.0 至 64.0 之间"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号 {numerator}/{denominator} 无效：分子须在 1 至 32 之间，分母须为 1/2/4/8/16/32"
                )
            }
            Self::InvalidRttConfig { reason } => {
                write!(f, "往返延迟滤波配置无效：{reason}")
            }
            Self::InvalidTimestampOrder {
                t1_us,
                t2_us,
                t3_us,
                t4_us,
            } => {
                write!(
                    f,
                    "四时间戳顺序非法：t1={t1_us}、t2={t2_us}、t3={t3_us}、t4={t4_us}"
                )
            }
            Self::InvalidRttSample { rtt_us } => {
                write!(f, "往返延迟样本 {rtt_us} 微秒非法，不能为负数")
            }
            Self::InvalidStartStopPolicy { reason } => {
                write!(f, "启停同步策略配置无效：{reason}")
            }
            Self::PeerAlreadyExists { peer_id } => {
                write!(f, "对等节点 {peer_id} 已存在，无法重复注册")
            }
            Self::PeerNotFound { peer_id } => {
                write!(f, "未找到对等节点 {peer_id}")
            }
            Self::PeerCapacityExceeded { max_peers } => {
                write!(f, "活跃对等节点数量已达上限 {max_peers}")
            }
            Self::SelfPeerMismatch { peer_id } => {
                write!(f, "不能将本机节点 {peer_id} 作为远端对等节点注册或更新")
            }
            Self::SequenceRegression {
                peer_id,
                last_seq,
                received_seq,
            } => {
                write!(
                    f,
                    "对等节点 {peer_id} 心跳序号回退：已接收 {last_seq}，新收到 {received_seq}"
                )
            }
            Self::SessionMismatch { expected, actual } => {
                write!(f, "会话标识不匹配：期望 {expected}，实际 {actual}")
            }
            Self::InvalidAuditCapacity { max_entries } => {
                write!(f, "审计日志容量 {max_entries} 非法，必须大于 0")
            }
            Self::InvalidBeatValue { beat } => {
                write!(f, "节拍值 {beat} 非法，必须为有限数值")
            }
        }
    }
}

impl Error for LinkSyncError {}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PeerId(String);

impl PeerId {
    pub fn new(raw: impl Into<String>) -> Result<Self, LinkSyncError> {
        let value = raw.into();
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(LinkSyncError::EmptyIdentifier {
                field: "节点标识".to_string(),
            });
        }
        if trimmed.len() > 64 {
            return Err(LinkSyncError::IdentifierTooLong {
                field: "节点标识".to_string(),
                len: trimmed.len(),
                max_len: 64,
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionId(String);

impl SessionId {
    pub fn new(raw: impl Into<String>) -> Result<Self, LinkSyncError> {
        let value = raw.into();
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(LinkSyncError::EmptyIdentifier {
                field: "会话标识".to_string(),
            });
        }
        if trimmed.len() > 64 {
            return Err(LinkSyncError::IdentifierTooLong {
                field: "会话标识".to_string(),
                len: trimmed.len(),
                max_len: 64,
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSignature {
    numerator: u8,
    denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, LinkSyncError> {
        let denom_ok = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !denom_ok {
            return Err(LinkSyncError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn common_four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn numerator(self) -> u8 {
        self.numerator
    }

    pub fn denominator(self) -> u8 {
        self.denominator
    }

    pub fn beats_per_bar_quarter_units(self) -> f64 {
        f64::from(self.numerator) * (4.0 / f64::from(self.denominator))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuantumConfig {
    pub quantum_beats: f64,
    pub time_signature: TimeSignature,
    pub min_bpm: f64,
    pub max_bpm: f64,
}

impl Default for QuantumConfig {
    fn default() -> Self {
        Self {
            quantum_beats: 4.0,
            time_signature: TimeSignature::common_four_four(),
            min_bpm: 20.0,
            max_bpm: 999.0,
        }
    }
}

impl QuantumConfig {
    pub fn validate(&self) -> Result<(), LinkSyncError> {
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm < 1.0
            || self.max_bpm <= self.min_bpm
            || self.max_bpm > 2000.0
        {
            return Err(LinkSyncError::InvalidBpmRange {
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        if !self.quantum_beats.is_finite() || self.quantum_beats < 1.0 || self.quantum_beats > 64.0
        {
            return Err(LinkSyncError::InvalidQuantum {
                quantum: format!("{}", self.quantum_beats),
            });
        }
        TimeSignature::new(
            self.time_signature.numerator,
            self.time_signature.denominator,
        )?;
        Ok(())
    }

    pub fn validate_bpm(&self, bpm: f64) -> Result<(), LinkSyncError> {
        if !bpm.is_finite() || bpm < self.min_bpm || bpm > self.max_bpm {
            return Err(LinkSyncError::InvalidBpm {
                bpm: format!("{bpm}"),
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimelineState {
    pub bpm: f64,
    pub beat_origin: f64,
    pub time_origin_us: i64,
    pub revision: u64,
}

impl TimelineState {
    pub fn new(
        bpm: f64,
        beat_origin: f64,
        time_origin_us: i64,
        revision: u64,
        config: &QuantumConfig,
    ) -> Result<Self, LinkSyncError> {
        config.validate()?;
        config.validate_bpm(bpm)?;
        if !beat_origin.is_finite() {
            return Err(LinkSyncError::InvalidBeatValue {
                beat: format!("{beat_origin}"),
            });
        }
        Ok(Self {
            bpm,
            beat_origin,
            time_origin_us,
            revision,
        })
    }

    pub fn beat_duration_us(&self) -> f64 {
        60_000_000.0 / self.bpm
    }

    pub fn beat_at_time_us(&self, time_us: i64) -> f64 {
        let delta_us = (time_us as f64) - (self.time_origin_us as f64);
        self.beat_origin + delta_us / self.beat_duration_us()
    }

    pub fn time_us_at_beat(&self, beat: f64) -> i64 {
        let delta_beats = beat - self.beat_origin;
        let delta_us = delta_beats * self.beat_duration_us();
        let target = (self.time_origin_us as f64) + delta_us;
        target.round() as i64
    }

    pub fn phase_at_time_us(&self, time_us: i64, quantum_beats: f64) -> f64 {
        positive_mod(self.beat_at_time_us(time_us), quantum_beats)
    }

    pub fn with_tempo_at_time(
        &self,
        new_bpm: f64,
        at_time_us: i64,
        config: &QuantumConfig,
    ) -> Result<Self, LinkSyncError> {
        config.validate_bpm(new_bpm)?;
        let current_beat = self.beat_at_time_us(at_time_us);
        Ok(Self {
            bpm: new_bpm,
            beat_origin: current_beat,
            time_origin_us: at_time_us,
            revision: self.revision.saturating_add(1),
        })
    }

    pub fn with_forced_beat_at_time(
        &self,
        beat: f64,
        at_time_us: i64,
    ) -> Result<Self, LinkSyncError> {
        if !beat.is_finite() {
            return Err(LinkSyncError::InvalidBeatValue {
                beat: format!("{beat}"),
            });
        }
        Ok(Self {
            bpm: self.bpm,
            beat_origin: beat,
            time_origin_us: at_time_us,
            revision: self.revision.saturating_add(1),
        })
    }

    pub fn with_requested_beat_at_time(
        &self,
        requested_beat: f64,
        at_time_us: i64,
        quantum_beats: f64,
    ) -> Result<Self, LinkSyncError> {
        if !requested_beat.is_finite() {
            return Err(LinkSyncError::InvalidBeatValue {
                beat: format!("{requested_beat}"),
            });
        }
        if !quantum_beats.is_finite() || quantum_beats < 1.0 || quantum_beats > 64.0 {
            return Err(LinkSyncError::InvalidQuantum {
                quantum: format!("{quantum_beats}"),
            });
        }
        let current_beat = self.beat_at_time_us(at_time_us);
        let current_phase = positive_mod(current_beat, quantum_beats);
        let desired_phase = positive_mod(requested_beat, quantum_beats);
        let mut diff = desired_phase - current_phase;
        let half = quantum_beats * 0.5;
        if diff > half {
            diff -= quantum_beats;
        } else if diff < -half {
            diff += quantum_beats;
        }
        let aligned_beat = current_beat + diff;
        Ok(Self {
            bpm: self.bpm,
            beat_origin: aligned_beat,
            time_origin_us: at_time_us,
            revision: self.revision.saturating_add(1),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SessionTimelineSnapshot {
    pub session_id: SessionId,
    pub author_peer_id: PeerId,
    pub timeline: TimelineState,
    pub updated_at_us: i64,
    pub peer_count_hint: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TimelineMergeOutcome {
    AdoptedRemoteRevision,
    AdoptedRemoteTimestamp,
    AdoptedRemotePeerTieBreak,
    AdoptedRemoteLargerSession,
    KeptLocalNewer,
    NoChangeIdentical,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaseSnapshot {
    pub beat: f64,
    pub phase: f64,
    pub quantum_beats: f64,
    pub bar_index: i64,
    pub beat_in_bar: f64,
    pub fraction_in_beat: f64,
    pub remaining_to_next_quantum_beats: f64,
    pub remaining_to_next_quantum_us: i64,
    pub next_quantum_time_us: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaseAlignmentResult {
    pub local_phase_before: f64,
    pub target_phase: f64,
    pub phase_error_beats: f64,
    pub wait_beats_to_boundary: f64,
    pub wait_us_to_boundary: i64,
    pub target_time_us: i64,
    pub aligned_beat: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StartStopState {
    pub is_playing: bool,
    pub time_us: i64,
    pub revision: u64,
    pub source_peer_id: PeerId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartStopSyncPolicy {
    pub enabled: bool,
    pub block_incoming: bool,
    pub block_outgoing: bool,
    pub quantize_start_to_quantum: bool,
    pub ignore_stale_window_us: i64,
}

impl Default for StartStopSyncPolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            block_incoming: false,
            block_outgoing: false,
            quantize_start_to_quantum: true,
            ignore_stale_window_us: 2_000_000,
        }
    }
}

impl StartStopSyncPolicy {
    pub fn validate(&self) -> Result<(), LinkSyncError> {
        if self.ignore_stale_window_us < 0 {
            return Err(LinkSyncError::InvalidStartStopPolicy {
                reason: "过期时间窗口不能为负数".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StartStopBroadcastPacket {
    pub session_id: SessionId,
    pub state: StartStopState,
    pub target_beat: f64,
    pub quantized: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StartStopApplyOutcome {
    AppliedImmediate {
        is_playing: bool,
        time_us: i64,
    },
    ScheduledOnQuantum {
        is_playing: bool,
        trigger_time_us: i64,
        trigger_beat: f64,
    },
    IgnoredDisabled,
    IgnoredIncomingMasked,
    IgnoredStale {
        age_us: i64,
    },
    IgnoredOlderRevision {
        local_revision: u64,
        remote_revision: u64,
    },
    IgnoredDuplicate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeerStatus {
    Active,
    Suspect,
    Evicted,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RttFilterConfig {
    pub ewma_alpha: f64,
    pub max_samples: usize,
    pub outlier_multiplier: f64,
    pub suspect_timeout_us: i64,
    pub evict_timeout_us: i64,
    pub min_valid_rtt_us: i64,
    pub max_valid_rtt_us: i64,
}

impl Default for RttFilterConfig {
    fn default() -> Self {
        Self {
            ewma_alpha: 0.2,
            max_samples: 16,
            outlier_multiplier: 3.0,
            suspect_timeout_us: 1_500_000,
            evict_timeout_us: 4_000_000,
            min_valid_rtt_us: 0,
            max_valid_rtt_us: 500_000,
        }
    }
}

impl RttFilterConfig {
    pub fn validate(&self) -> Result<(), LinkSyncError> {
        if !self.ewma_alpha.is_finite() || self.ewma_alpha <= 0.0 || self.ewma_alpha > 1.0 {
            return Err(LinkSyncError::InvalidRttConfig {
                reason: "平滑系数必须位于 (0.0, 1.0] 区间".to_string(),
            });
        }
        if self.max_samples == 0 || self.max_samples > 128 {
            return Err(LinkSyncError::InvalidRttConfig {
                reason: "滑动窗口容量必须位于 1 至 128 之间".to_string(),
            });
        }
        if !self.outlier_multiplier.is_finite() || self.outlier_multiplier < 1.0 {
            return Err(LinkSyncError::InvalidRttConfig {
                reason: "离群值阈值倍率必须大于等于 1.0".to_string(),
            });
        }
        if self.suspect_timeout_us <= 0 || self.evict_timeout_us < self.suspect_timeout_us {
            return Err(LinkSyncError::InvalidRttConfig {
                reason: "超时阈值非法：摘除超时必须大于等于疑似超时且均为正数".to_string(),
            });
        }
        if self.min_valid_rtt_us < 0 || self.max_valid_rtt_us <= self.min_valid_rtt_us {
            return Err(LinkSyncError::InvalidRttConfig {
                reason: "合法往返延迟上下限配置非法".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockExchangeTimestamps {
    pub t1_local_send_us: i64,
    pub t2_remote_recv_us: i64,
    pub t3_remote_send_us: i64,
    pub t4_local_recv_us: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockOffsetSample {
    pub rtt_us: i64,
    pub clock_offset_us: i64,
}

impl ClockExchangeTimestamps {
    pub fn calculate(&self) -> Result<ClockOffsetSample, LinkSyncError> {
        if self.t4_local_recv_us < self.t1_local_send_us
            || self.t3_remote_send_us < self.t2_remote_recv_us
        {
            return Err(LinkSyncError::InvalidTimestampOrder {
                t1_us: self.t1_local_send_us,
                t2_us: self.t2_remote_recv_us,
                t3_us: self.t3_remote_send_us,
                t4_us: self.t4_local_recv_us,
            });
        }
        let total = i128::from(self.t4_local_recv_us) - i128::from(self.t1_local_send_us);
        let remote_hold = i128::from(self.t3_remote_send_us) - i128::from(self.t2_remote_recv_us);
        let rtt = total - remote_hold;
        if rtt < 0 {
            return Err(LinkSyncError::InvalidRttSample { rtt_us: rtt as i64 });
        }
        let offset = (i128::from(self.t2_remote_recv_us) - i128::from(self.t1_local_send_us)
            + i128::from(self.t3_remote_send_us)
            - i128::from(self.t4_local_recv_us))
            / 2;
        Ok(ClockOffsetSample {
            rtt_us: rtt as i64,
            clock_offset_us: offset as i64,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RttFilter {
    samples: Vec<i64>,
    smoothed_rtt_us: Option<f64>,
    jitter_us: f64,
    clock_offset_us: f64,
    accepted_count: u64,
    rejected_outlier_count: u64,
}

impl Default for RttFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl RttFilter {
    pub fn new() -> Self {
        Self {
            samples: Vec::new(),
            smoothed_rtt_us: None,
            jitter_us: 0.0,
            clock_offset_us: 0.0,
            accepted_count: 0,
            rejected_outlier_count: 0,
        }
    }

    pub fn median_rtt_us(&self) -> Option<i64> {
        if self.samples.is_empty() {
            return None;
        }
        let mut sorted = self.samples.clone();
        sorted.sort_unstable();
        let mid = sorted.len() / 2;
        if sorted.len() % 2 == 1 {
            Some(sorted[mid])
        } else {
            Some((sorted[mid - 1] + sorted[mid]) / 2)
        }
    }

    pub fn record_sample(
        &mut self,
        sample: ClockOffsetSample,
        config: &RttFilterConfig,
    ) -> Result<bool, LinkSyncError> {
        config.validate()?;
        if sample.rtt_us < 0 {
            return Err(LinkSyncError::InvalidRttSample {
                rtt_us: sample.rtt_us,
            });
        }
        if sample.rtt_us < config.min_valid_rtt_us || sample.rtt_us > config.max_valid_rtt_us {
            self.rejected_outlier_count = self.rejected_outlier_count.saturating_add(1);
            return Ok(false);
        }
        if self.samples.len() >= 3
            && let Some(median) = self.median_rtt_us()
        {
            let baseline = (median.max(1)) as f64;
            let upper = baseline * config.outlier_multiplier;
            if (sample.rtt_us as f64) > upper {
                self.rejected_outlier_count = self.rejected_outlier_count.saturating_add(1);
                return Ok(false);
            }
        }
        if self.samples.len() >= config.max_samples {
            self.samples.remove(0);
        }
        self.samples.push(sample.rtt_us);
        let rtt_f = sample.rtt_us as f64;
        let alpha = config.ewma_alpha;
        match self.smoothed_rtt_us {
            None => {
                self.smoothed_rtt_us = Some(rtt_f);
                self.jitter_us = 0.0;
                self.clock_offset_us = sample.clock_offset_us as f64;
            }
            Some(prev) => {
                let delta = (rtt_f - prev).abs();
                self.smoothed_rtt_us = Some(prev + alpha * (rtt_f - prev));
                self.jitter_us = self.jitter_us + alpha * (delta - self.jitter_us);
                self.clock_offset_us = self.clock_offset_us
                    + alpha * ((sample.clock_offset_us as f64) - self.clock_offset_us);
            }
        }
        self.accepted_count = self.accepted_count.saturating_add(1);
        Ok(true)
    }

    pub fn smoothed_rtt_us(&self) -> Option<f64> {
        self.smoothed_rtt_us
    }

    pub fn jitter_us(&self) -> f64 {
        self.jitter_us
    }

    pub fn estimated_clock_offset_us(&self) -> f64 {
        self.clock_offset_us
    }

    pub fn one_way_latency_us(&self) -> Option<f64> {
        self.smoothed_rtt_us.map(|v| v * 0.5)
    }

    pub fn min_rtt_us(&self) -> Option<i64> {
        self.samples.iter().copied().min()
    }

    pub fn max_rtt_us(&self) -> Option<i64> {
        self.samples.iter().copied().max()
    }

    pub fn accepted_count(&self) -> u64 {
        self.accepted_count
    }

    pub fn rejected_outlier_count(&self) -> u64 {
        self.rejected_outlier_count
    }

    pub fn window_len(&self) -> usize {
        self.samples.len()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PeerEntry {
    pub peer_id: PeerId,
    pub display_name: String,
    pub session_id: SessionId,
    pub protocol_version: u16,
    pub last_heartbeat_us: i64,
    pub last_sequence: u64,
    pub status: PeerStatus,
    pub is_start_stop_enabled: bool,
    pub rtt_filter: RttFilter,
    pub reported_timeline: Option<TimelineState>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeartbeatSweepReport {
    pub marked_suspect: BTreeSet<PeerId>,
    pub evicted: BTreeSet<PeerId>,
    pub remaining_active_count: usize,
    pub remaining_suspect_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkAuditEntry {
    pub sequence: u64,
    pub timestamp_us: i64,
    pub category: String,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct LinkSyncEngine {
    local_peer_id: PeerId,
    session_id: SessionId,
    quantum_config: QuantumConfig,
    timeline: TimelineState,
    last_timeline_author: PeerId,
    last_timeline_updated_us: i64,
    start_stop_state: StartStopState,
    start_stop_policy: StartStopSyncPolicy,
    rtt_config: RttFilterConfig,
    max_peers: usize,
    peers: BTreeMap<PeerId, PeerEntry>,
    evicted_peers: BTreeSet<PeerId>,
    audit_log: Vec<LinkAuditEntry>,
    audit_capacity: usize,
    next_audit_seq: u64,
}

impl LinkSyncEngine {
    pub fn new(
        local_peer_id: PeerId,
        session_id: SessionId,
        initial_bpm: f64,
        initial_time_us: i64,
        quantum_config: QuantumConfig,
        start_stop_policy: StartStopSyncPolicy,
        rtt_config: RttFilterConfig,
        max_peers: usize,
        audit_capacity: usize,
    ) -> Result<Self, LinkSyncError> {
        quantum_config.validate()?;
        start_stop_policy.validate()?;
        rtt_config.validate()?;
        if max_peers == 0 {
            return Err(LinkSyncError::PeerCapacityExceeded { max_peers: 0 });
        }
        if audit_capacity == 0 {
            return Err(LinkSyncError::InvalidAuditCapacity { max_entries: 0 });
        }
        let timeline = TimelineState::new(initial_bpm, 0.0, initial_time_us, 1, &quantum_config)?;
        let start_stop_state = StartStopState {
            is_playing: false,
            time_us: initial_time_us,
            revision: 1,
            source_peer_id: local_peer_id.clone(),
        };
        let mut engine = Self {
            last_timeline_author: local_peer_id.clone(),
            local_peer_id,
            session_id,
            quantum_config,
            timeline,
            last_timeline_updated_us: initial_time_us,
            start_stop_state,
            start_stop_policy,
            rtt_config,
            max_peers,
            peers: BTreeMap::new(),
            evicted_peers: BTreeSet::new(),
            audit_log: Vec::new(),
            audit_capacity,
            next_audit_seq: 1,
        };
        engine.push_audit(
            initial_time_us,
            "初始化",
            format!(
                "已创建无中心同步会话 {}，初始速度 {:.2} BPM，量子 {:.2} 拍",
                engine.session_id.as_str(),
                engine.timeline.bpm,
                engine.quantum_config.quantum_beats
            ),
        );
        Ok(engine)
    }

    fn push_audit(&mut self, timestamp_us: i64, category: &str, message: String) {
        let entry = LinkAuditEntry {
            sequence: self.next_audit_seq,
            timestamp_us,
            category: category.to_string(),
            message,
        };
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        if self.audit_log.len() >= self.audit_capacity {
            self.audit_log.remove(0);
        }
        self.audit_log.push(entry);
    }

    pub fn local_peer_id(&self) -> &PeerId {
        &self.local_peer_id
    }

    pub fn session_id(&self) -> &SessionId {
        &self.session_id
    }

    pub fn quantum_config(&self) -> QuantumConfig {
        self.quantum_config
    }

    pub fn timeline(&self) -> TimelineState {
        self.timeline
    }

    pub fn start_stop_state(&self) -> &StartStopState {
        &self.start_stop_state
    }

    pub fn start_stop_policy(&self) -> StartStopSyncPolicy {
        self.start_stop_policy
    }

    pub fn rtt_config(&self) -> RttFilterConfig {
        self.rtt_config
    }

    pub fn active_peer_count(&self) -> usize {
        self.peers
            .values()
            .filter(|peer| peer.status == PeerStatus::Active)
            .count()
    }

    pub fn total_session_peers(&self) -> usize {
        self.peers.len().saturating_add(1)
    }

    pub fn peers(&self) -> &BTreeMap<PeerId, PeerEntry> {
        &self.peers
    }

    pub fn evicted_peers(&self) -> &BTreeSet<PeerId> {
        &self.evicted_peers
    }

    pub fn audit_log(&self) -> &[LinkAuditEntry] {
        &self.audit_log
    }

    pub fn set_quantum_config(
        &mut self,
        config: QuantumConfig,
        now_us: i64,
    ) -> Result<(), LinkSyncError> {
        config.validate()?;
        config.validate_bpm(self.timeline.bpm)?;
        self.quantum_config = config;
        self.push_audit(
            now_us,
            "量子配置",
            format!(
                "已更新节拍量子为 {:.2} 拍，拍号 {}/{}",
                config.quantum_beats,
                config.time_signature.numerator(),
                config.time_signature.denominator()
            ),
        );
        Ok(())
    }

    pub fn set_local_tempo(
        &mut self,
        new_bpm: f64,
        now_us: i64,
    ) -> Result<TimelineState, LinkSyncError> {
        let updated = self
            .timeline
            .with_tempo_at_time(new_bpm, now_us, &self.quantum_config)?;
        self.timeline = updated;
        self.last_timeline_author = self.local_peer_id.clone();
        self.last_timeline_updated_us = now_us;
        self.push_audit(
            now_us,
            "速度变更",
            format!(
                "本机速度已调整为 {:.2} BPM（修订 {}）",
                updated.bpm, updated.revision
            ),
        );
        Ok(updated)
    }

    pub fn request_beat_at_time(
        &mut self,
        requested_beat: f64,
        at_time_us: i64,
    ) -> Result<TimelineState, LinkSyncError> {
        let updated = self.timeline.with_requested_beat_at_time(
            requested_beat,
            at_time_us,
            self.quantum_config.quantum_beats,
        )?;
        self.timeline = updated;
        self.last_timeline_author = self.local_peer_id.clone();
        self.last_timeline_updated_us = at_time_us;
        self.push_audit(
            at_time_us,
            "相位请求",
            format!(
                "已按量子 {:.2} 拍平滑对齐目标节拍 {:.3}（修订 {}）",
                self.quantum_config.quantum_beats, requested_beat, updated.revision
            ),
        );
        Ok(updated)
    }

    pub fn force_beat_at_time(
        &mut self,
        beat: f64,
        at_time_us: i64,
    ) -> Result<TimelineState, LinkSyncError> {
        let updated = self.timeline.with_forced_beat_at_time(beat, at_time_us)?;
        self.timeline = updated;
        self.last_timeline_author = self.local_peer_id.clone();
        self.last_timeline_updated_us = at_time_us;
        self.push_audit(
            at_time_us,
            "强制对齐",
            format!(
                "已强制将时间线锚定到节拍 {:.3}（修订 {}）",
                beat, updated.revision
            ),
        );
        Ok(updated)
    }

    pub fn snapshot_phase(&self, time_us: i64) -> PhaseSnapshot {
        let quantum = self.quantum_config.quantum_beats;
        let beat = self.timeline.beat_at_time_us(time_us);
        let phase = positive_mod(beat, quantum);
        let bar_beats = self
            .quantum_config
            .time_signature
            .beats_per_bar_quarter_units();
        let bar_index = (beat / bar_beats).floor() as i64;
        let beat_in_bar = positive_mod(beat, bar_beats);
        let fraction_in_beat = positive_mod(beat, 1.0);
        let remaining_beats = if phase == 0.0 {
            quantum
        } else {
            quantum - phase
        };
        let remaining_us = (remaining_beats * self.timeline.beat_duration_us()).round() as i64;
        PhaseSnapshot {
            beat,
            phase,
            quantum_beats: quantum,
            bar_index,
            beat_in_bar,
            fraction_in_beat,
            remaining_to_next_quantum_beats: remaining_beats,
            remaining_to_next_quantum_us: remaining_us,
            next_quantum_time_us: time_us.saturating_add(remaining_us),
        }
    }

    pub fn align_to_target_phase(
        &self,
        target_phase: f64,
        now_us: i64,
    ) -> Result<PhaseAlignmentResult, LinkSyncError> {
        if !target_phase.is_finite() {
            return Err(LinkSyncError::InvalidBeatValue {
                beat: format!("{target_phase}"),
            });
        }
        let quantum = self.quantum_config.quantum_beats;
        let normalized_target = positive_mod(target_phase, quantum);
        let current = self.snapshot_phase(now_us);
        let mut error = normalized_target - current.phase;
        let half = quantum * 0.5;
        if error > half {
            error -= quantum;
        } else if error < -half {
            error += quantum;
        }
        let wait_beats = if normalized_target >= current.phase {
            normalized_target - current.phase
        } else {
            quantum - current.phase + normalized_target
        };
        let wait_us = (wait_beats * self.timeline.beat_duration_us()).round() as i64;
        Ok(PhaseAlignmentResult {
            local_phase_before: current.phase,
            target_phase: normalized_target,
            phase_error_beats: error,
            wait_beats_to_boundary: wait_beats,
            wait_us_to_boundary: wait_us,
            target_time_us: now_us.saturating_add(wait_us),
            aligned_beat: current.beat + wait_beats,
        })
    }

    pub fn set_local_start_stop_mask(
        &mut self,
        block_incoming: bool,
        block_outgoing: bool,
        now_us: i64,
    ) {
        self.start_stop_policy.block_incoming = block_incoming;
        self.start_stop_policy.block_outgoing = block_outgoing;
        self.push_audit(
            now_us,
            "屏蔽开关",
            format!("本地启停屏蔽开关已更新：屏蔽入站={block_incoming}，屏蔽出站={block_outgoing}"),
        );
    }

    pub fn set_start_stop_sync_enabled(&mut self, enabled: bool, now_us: i64) {
        self.start_stop_policy.enabled = enabled;
        self.push_audit(
            now_us,
            "启停开关",
            format!("全局启停同步状态已切换为：{enabled}"),
        );
    }

    pub fn local_set_playing(
        &mut self,
        is_playing: bool,
        now_us: i64,
    ) -> Option<StartStopBroadcastPacket> {
        let next_rev = self.start_stop_state.revision.saturating_add(1);
        let quantized = is_playing && self.start_stop_policy.quantize_start_to_quantum;
        let effective_time_us = if quantized {
            self.snapshot_phase(now_us).next_quantum_time_us
        } else {
            now_us
        };
        let target_beat = self.timeline.beat_at_time_us(effective_time_us);
        self.start_stop_state = StartStopState {
            is_playing,
            time_us: effective_time_us,
            revision: next_rev,
            source_peer_id: self.local_peer_id.clone(),
        };
        if !self.start_stop_policy.enabled || self.start_stop_policy.block_outgoing {
            self.push_audit(
                now_us,
                "启停本地",
                format!("本机播放状态切换为 {is_playing}（已由本地开关屏蔽对外广播）"),
            );
            return None;
        }
        self.push_audit(
            now_us,
            "启停广播",
            format!("已生成启停同步广播：播放={is_playing}，量子量化={quantized}，修订 {next_rev}"),
        );
        Some(StartStopBroadcastPacket {
            session_id: self.session_id.clone(),
            state: self.start_stop_state.clone(),
            target_beat,
            quantized,
        })
    }

    pub fn apply_remote_start_stop(
        &mut self,
        packet: &StartStopBroadcastPacket,
        now_us: i64,
    ) -> Result<StartStopApplyOutcome, LinkSyncError> {
        if packet.session_id != self.session_id {
            return Err(LinkSyncError::SessionMismatch {
                expected: self.session_id.as_str().to_string(),
                actual: packet.session_id.as_str().to_string(),
            });
        }
        if !self.start_stop_policy.enabled {
            return Ok(StartStopApplyOutcome::IgnoredDisabled);
        }
        if self.start_stop_policy.block_incoming {
            self.push_audit(
                now_us,
                "启停忽略",
                format!(
                    "已按本地入站屏蔽开关忽略节点 {} 的启停广播",
                    packet.state.source_peer_id.as_str()
                ),
            );
            return Ok(StartStopApplyOutcome::IgnoredIncomingMasked);
        }
        let age_us = now_us.saturating_sub(packet.state.time_us);
        if self.start_stop_policy.ignore_stale_window_us > 0
            && age_us > self.start_stop_policy.ignore_stale_window_us
        {
            return Ok(StartStopApplyOutcome::IgnoredStale { age_us });
        }
        if packet.state.revision < self.start_stop_state.revision {
            return Ok(StartStopApplyOutcome::IgnoredOlderRevision {
                local_revision: self.start_stop_state.revision,
                remote_revision: packet.state.revision,
            });
        }
        if packet.state.revision == self.start_stop_state.revision
            && packet.state.is_playing == self.start_stop_state.is_playing
            && packet.state.source_peer_id == self.start_stop_state.source_peer_id
        {
            return Ok(StartStopApplyOutcome::IgnoredDuplicate);
        }
        if packet.state.revision == self.start_stop_state.revision
            && packet.state.source_peer_id.as_str() < self.start_stop_state.source_peer_id.as_str()
        {
            return Ok(StartStopApplyOutcome::IgnoredOlderRevision {
                local_revision: self.start_stop_state.revision,
                remote_revision: packet.state.revision,
            });
        }
        self.start_stop_state = packet.state.clone();
        if packet.quantized && packet.state.is_playing && packet.state.time_us > now_us {
            self.push_audit(
                now_us,
                "启停排期",
                format!(
                    "已接收节点 {} 的量子对齐启动广播，将于 {} 微秒处触发",
                    packet.state.source_peer_id.as_str(),
                    packet.state.time_us
                ),
            );
            Ok(StartStopApplyOutcome::ScheduledOnQuantum {
                is_playing: true,
                trigger_time_us: packet.state.time_us,
                trigger_beat: packet.target_beat,
            })
        } else {
            self.push_audit(
                now_us,
                "启停应用",
                format!(
                    "已应用节点 {} 的启停广播：播放={}",
                    packet.state.source_peer_id.as_str(),
                    packet.state.is_playing
                ),
            );
            Ok(StartStopApplyOutcome::AppliedImmediate {
                is_playing: packet.state.is_playing,
                time_us: packet.state.time_us,
            })
        }
    }

    pub fn export_timeline_snapshot(&self, now_us: i64) -> SessionTimelineSnapshot {
        SessionTimelineSnapshot {
            session_id: self.session_id.clone(),
            author_peer_id: self.last_timeline_author.clone(),
            timeline: self.timeline,
            updated_at_us: now_us,
            peer_count_hint: self.total_session_peers(),
        }
    }

    pub fn merge_timeline_snapshot(
        &mut self,
        remote: &SessionTimelineSnapshot,
        now_us: i64,
    ) -> Result<TimelineMergeOutcome, LinkSyncError> {
        self.quantum_config.validate_bpm(remote.timeline.bpm)?;
        if !remote.timeline.beat_origin.is_finite() {
            return Err(LinkSyncError::InvalidBeatValue {
                beat: format!("{}", remote.timeline.beat_origin),
            });
        }
        if remote.session_id != self.session_id {
            return Err(LinkSyncError::SessionMismatch {
                expected: self.session_id.as_str().to_string(),
                actual: remote.session_id.as_str().to_string(),
            });
        }
        if let Some(peer) = self.peers.get_mut(&remote.author_peer_id) {
            peer.reported_timeline = Some(remote.timeline);
        }
        let local_count = self.total_session_peers();
        let identical = self.timeline.revision == remote.timeline.revision
            && canonical_f64_bits(self.timeline.bpm) == canonical_f64_bits(remote.timeline.bpm)
            && canonical_f64_bits(self.timeline.beat_origin)
                == canonical_f64_bits(remote.timeline.beat_origin)
            && self.timeline.time_origin_us == remote.timeline.time_origin_us;
        if identical {
            return Ok(TimelineMergeOutcome::NoChangeIdentical);
        }
        let outcome = if remote.peer_count_hint > local_count {
            TimelineMergeOutcome::AdoptedRemoteLargerSession
        } else if remote.peer_count_hint < local_count {
            TimelineMergeOutcome::KeptLocalNewer
        } else if remote.timeline.revision > self.timeline.revision {
            TimelineMergeOutcome::AdoptedRemoteRevision
        } else if remote.timeline.revision < self.timeline.revision {
            TimelineMergeOutcome::KeptLocalNewer
        } else if remote.updated_at_us > self.last_timeline_updated_us {
            TimelineMergeOutcome::AdoptedRemoteTimestamp
        } else if remote.updated_at_us < self.last_timeline_updated_us {
            TimelineMergeOutcome::KeptLocalNewer
        } else if remote.author_peer_id.as_str() > self.last_timeline_author.as_str() {
            TimelineMergeOutcome::AdoptedRemotePeerTieBreak
        } else {
            TimelineMergeOutcome::KeptLocalNewer
        };
        if !matches!(outcome, TimelineMergeOutcome::KeptLocalNewer) {
            self.timeline = remote.timeline;
            self.last_timeline_author = remote.author_peer_id.clone();
            self.last_timeline_updated_us = remote.updated_at_us;
            self.push_audit(
                now_us,
                "时间线合并",
                format!(
                    "已合并节点 {} 的时间线：速度 {:.2} BPM，修订 {}",
                    remote.author_peer_id.as_str(),
                    remote.timeline.bpm,
                    remote.timeline.revision
                ),
            );
        }
        Ok(outcome)
    }

    pub fn register_peer(
        &mut self,
        peer_id: PeerId,
        display_name: impl Into<String>,
        protocol_version: u16,
        is_start_stop_enabled: bool,
        now_us: i64,
    ) -> Result<(), LinkSyncError> {
        if peer_id == self.local_peer_id {
            return Err(LinkSyncError::SelfPeerMismatch {
                peer_id: peer_id.as_str().to_string(),
            });
        }
        if self.peers.contains_key(&peer_id) {
            return Err(LinkSyncError::PeerAlreadyExists {
                peer_id: peer_id.as_str().to_string(),
            });
        }
        if self.peers.len() >= self.max_peers {
            return Err(LinkSyncError::PeerCapacityExceeded {
                max_peers: self.max_peers,
            });
        }
        let name = display_name.into();
        self.evicted_peers.remove(&peer_id);
        self.peers.insert(
            peer_id.clone(),
            PeerEntry {
                peer_id: peer_id.clone(),
                display_name: name.clone(),
                session_id: self.session_id.clone(),
                protocol_version,
                last_heartbeat_us: now_us,
                last_sequence: 0,
                status: PeerStatus::Active,
                is_start_stop_enabled,
                rtt_filter: RttFilter::new(),
                reported_timeline: None,
            },
        );
        self.push_audit(
            now_us,
            "节点加入",
            format!("对等节点 {}（{name}）已加入会话", peer_id.as_str()),
        );
        Ok(())
    }

    pub fn record_peer_heartbeat(
        &mut self,
        peer_id: &PeerId,
        sequence: u64,
        timestamps: &ClockExchangeTimestamps,
        now_us: i64,
    ) -> Result<bool, LinkSyncError> {
        let sample = timestamps.calculate()?;
        let rtt_config = self.rtt_config;
        let peer = self
            .peers
            .get_mut(peer_id)
            .ok_or_else(|| LinkSyncError::PeerNotFound {
                peer_id: peer_id.as_str().to_string(),
            })?;
        if sequence < peer.last_sequence {
            return Err(LinkSyncError::SequenceRegression {
                peer_id: peer_id.as_str().to_string(),
                last_seq: peer.last_sequence,
                received_seq: sequence,
            });
        }
        let accepted = peer.rtt_filter.record_sample(sample, &rtt_config)?;
        peer.last_sequence = sequence;
        peer.last_heartbeat_us = now_us;
        peer.status = PeerStatus::Active;
        Ok(accepted)
    }

    pub fn sweep_stale_peers(&mut self, now_us: i64) -> HeartbeatSweepReport {
        let mut marked_suspect = BTreeSet::new();
        let mut evicted = BTreeSet::new();
        let suspect_timeout = self.rtt_config.suspect_timeout_us;
        let evict_timeout = self.rtt_config.evict_timeout_us;
        for (id, peer) in &mut self.peers {
            let idle_us = now_us.saturating_sub(peer.last_heartbeat_us);
            if idle_us >= evict_timeout {
                evicted.insert(id.clone());
            } else if idle_us >= suspect_timeout && peer.status != PeerStatus::Suspect {
                peer.status = PeerStatus::Suspect;
                marked_suspect.insert(id.clone());
            }
        }
        for id in &evicted {
            self.peers.remove(id);
            self.evicted_peers.insert(id.clone());
            self.push_audit(
                now_us,
                "节点摘除",
                format!("对等节点 {} 心跳超时，已从活跃会话中摘除", id.as_str()),
            );
        }
        for id in &marked_suspect {
            self.push_audit(
                now_us,
                "节点疑似超时",
                format!("对等节点 {} 超过疑似超时阈值，等待后续心跳", id.as_str()),
            );
        }
        let remaining_active_count = self
            .peers
            .values()
            .filter(|peer| peer.status == PeerStatus::Active)
            .count();
        let remaining_suspect_count = self
            .peers
            .values()
            .filter(|peer| peer.status == PeerStatus::Suspect)
            .count();
        HeartbeatSweepReport {
            marked_suspect,
            evicted,
            remaining_active_count,
            remaining_suspect_count,
        }
    }

    pub fn state_fingerprint(&self) -> String {
        let mut h = fnv1a_init();
        h = fnv1a_update(h, self.session_id.as_str().as_bytes());
        h = fnv1a_update(h, self.local_peer_id.as_str().as_bytes());
        h = fnv1a_update(h, &canonical_f64_bits(self.timeline.bpm).to_le_bytes());
        h = fnv1a_update(
            h,
            &canonical_f64_bits(self.timeline.beat_origin).to_le_bytes(),
        );
        h = fnv1a_update(h, &self.timeline.time_origin_us.to_le_bytes());
        h = fnv1a_update(h, &self.timeline.revision.to_le_bytes());
        h = fnv1a_update(
            h,
            &canonical_f64_bits(self.quantum_config.quantum_beats).to_le_bytes(),
        );
        h = fnv1a_update(h, &[self.quantum_config.time_signature.numerator()]);
        h = fnv1a_update(h, &[self.quantum_config.time_signature.denominator()]);
        h = fnv1a_update(h, &[u8::from(self.start_stop_state.is_playing)]);
        h = fnv1a_update(h, &self.start_stop_state.revision.to_le_bytes());
        h = fnv1a_update(h, &[u8::from(self.start_stop_policy.enabled)]);
        h = fnv1a_update(h, &[u8::from(self.start_stop_policy.block_incoming)]);
        h = fnv1a_update(h, &[u8::from(self.start_stop_policy.block_outgoing)]);
        for (peer_id, peer) in &self.peers {
            h = fnv1a_update(h, peer_id.as_str().as_bytes());
            h = fnv1a_update(h, &peer.last_sequence.to_le_bytes());
            h = fnv1a_update(h, &peer.last_heartbeat_us.to_le_bytes());
            let status_code = match peer.status {
                PeerStatus::Active => 1_u8,
                PeerStatus::Suspect => 2_u8,
                PeerStatus::Evicted => 3_u8,
            };
            h = fnv1a_update(h, &[status_code]);
        }
        format!("link-sync-v1:{h:016x}")
    }
}

#[cfg(test)]
mod tests;
