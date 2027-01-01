use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_BPM: f64 = 20.0;
const DEFAULT_MAX_BPM: f64 = 999.0;
const MIN_ALLOWED_QUANTUM: f64 = 1.0;
const MAX_ALLOWED_QUANTUM: f64 = 64.0;
const DEFAULT_QUANTUM: f64 = 4.0;
const DEFAULT_DEADBAND_BEATS: f64 = 0.002;
const DEFAULT_MAX_CATCHUP_RATE: f64 = 0.05;
const DEFAULT_PROPORTIONAL_GAIN: f64 = 0.6;
const DEFAULT_HARD_SNAP_THRESHOLD_BEATS: f64 = 0.35;
const DEFAULT_MAX_JITTER_US: f64 = 4_000.0;
const DEFAULT_JITTER_WINDOW_SAMPLES: usize = 32;
const DEFAULT_PROPOSAL_TTL_US: i64 = 5_000_000;
const DEFAULT_MIN_PEER_QUORUM: usize = 2;
const MAX_PEER_ID_LEN: usize = 64;
const US_PER_MINUTE: f64 = 60_000_000.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const EPSILON: f64 = 1e-12;

#[derive(Clone, Debug, PartialEq)]
pub enum PhaseSyncError {
    InvalidBpm {
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidQuantum {
        value: f64,
    },
    InvalidPhase {
        value: f64,
    },
    InvalidTimestamp {
        time_us: i64,
    },
    InvalidDuration {
        dt_us: i64,
    },
    InvalidConfig {
        field: String,
        detail: String,
    },
    InvalidPeerId {
        peer_id: String,
    },
    EmptyProposals,
    NoValidProposals,
    DuplicatePeerProposal {
        peer_id: String,
    },
    SequenceRegression {
        peer_id: String,
        previous: u64,
        current: u64,
    },
    EmptyJitterSamples,
    JitterSampleOrderError {
        previous_seq: u64,
        current_seq: u64,
    },
    JitterToleranceExceeded {
        rms_jitter_us: f64,
        max_jitter_us: f64,
    },
    InvalidStepCount {
        steps: usize,
    },
}

impl PhaseSyncError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidBpm { value, min, max } => {
                format!("速度值无效：{value}，允许范围为 [{min}, {max}] 拍/分")
            }
            Self::InvalidQuantum { value } => {
                format!("量子网格长度无效：{value}，必须为有限数值且位于 [1.0, 64.0] 拍之间")
            }
            Self::InvalidPhase { value } => {
                format!("节拍相位值无效：{value}，必须为有限实数")
            }
            Self::InvalidTimestamp { time_us } => {
                format!("时间戳无效：{time_us} 微秒，必须大于或等于 0")
            }
            Self::InvalidDuration { dt_us } => {
                format!("时间步长无效：{dt_us} 微秒，必须大于 0")
            }
            Self::InvalidConfig { field, detail } => {
                format!("同步配置字段“{field}”无效：{detail}")
            }
            Self::InvalidPeerId { peer_id } => {
                format!("节点标识无效：“{peer_id}”，不得为空、超长或包含控制字符")
            }
            Self::EmptyProposals => "速度提议列表为空，无法执行仲裁".to_string(),
            Self::NoValidProposals => "没有在有效期内且符合速度边界的提议可供仲裁".to_string(),
            Self::DuplicatePeerProposal { peer_id } => {
                format!("检测到来自节点“{peer_id}”的重复提议记录")
            }
            Self::SequenceRegression {
                peer_id,
                previous,
                current,
            } => {
                format!("节点“{peer_id}”的提议序号回退：上一序号 {previous}，当前序号 {current}")
            }
            Self::EmptyJitterSamples => "抖动采样序列为空，无法评估同步容限".to_string(),
            Self::JitterSampleOrderError {
                previous_seq,
                current_seq,
            } => {
                format!("抖动采样序号未严格递增：上一序号 {previous_seq}，当前序号 {current_seq}")
            }
            Self::JitterToleranceExceeded {
                rms_jitter_us,
                max_jitter_us,
            } => {
                format!(
                    "网络抖动超出容限：均方根抖动 {rms_jitter_us:.2} 微秒，最大允许 {max_jitter_us:.2} 微秒"
                )
            }
            Self::InvalidStepCount { steps } => {
                format!("追赶仿真步数无效：{steps}，必须大于 0")
            }
        }
    }
}

impl fmt::Display for PhaseSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for PhaseSyncError {}

#[derive(Clone, Debug, PartialEq)]
pub struct PhaseSyncConfig {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub default_quantum: f64,
    pub deadband_beats: f64,
    pub max_catchup_rate: f64,
    pub proportional_gain: f64,
    pub hard_snap_threshold_beats: f64,
    pub max_jitter_us: f64,
    pub jitter_window_samples: usize,
    pub proposal_ttl_us: i64,
    pub min_peer_quorum: usize,
}

impl Default for PhaseSyncConfig {
    fn default() -> Self {
        Self {
            min_bpm: DEFAULT_MIN_BPM,
            max_bpm: DEFAULT_MAX_BPM,
            default_quantum: DEFAULT_QUANTUM,
            deadband_beats: DEFAULT_DEADBAND_BEATS,
            max_catchup_rate: DEFAULT_MAX_CATCHUP_RATE,
            proportional_gain: DEFAULT_PROPORTIONAL_GAIN,
            hard_snap_threshold_beats: DEFAULT_HARD_SNAP_THRESHOLD_BEATS,
            max_jitter_us: DEFAULT_MAX_JITTER_US,
            jitter_window_samples: DEFAULT_JITTER_WINDOW_SAMPLES,
            proposal_ttl_us: DEFAULT_PROPOSAL_TTL_US,
            min_peer_quorum: DEFAULT_MIN_PEER_QUORUM,
        }
    }
}

impl PhaseSyncConfig {
    pub fn validate(&self) -> Result<(), PhaseSyncError> {
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm < DEFAULT_MIN_BPM
            || self.max_bpm > DEFAULT_MAX_BPM
            || self.min_bpm >= self.max_bpm
        {
            return Err(PhaseSyncError::InvalidConfig {
                field: "min_bpm/max_bpm".to_string(),
                detail: "速度上下界必须为有限数值、满足下界小于上界且位于 [20.0, 999.0] 范围内"
                    .to_string(),
            });
        }
        if !self.default_quantum.is_finite()
            || self.default_quantum < MIN_ALLOWED_QUANTUM
            || self.default_quantum > MAX_ALLOWED_QUANTUM
        {
            return Err(PhaseSyncError::InvalidQuantum {
                value: self.default_quantum,
            });
        }
        if !self.deadband_beats.is_finite()
            || self.deadband_beats < 0.0
            || self.deadband_beats >= 0.5
        {
            return Err(PhaseSyncError::InvalidConfig {
                field: "deadband_beats".to_string(),
                detail: "相位锁定死区必须位于 [0.0, 0.5) 拍之间".to_string(),
            });
        }
        if !self.max_catchup_rate.is_finite()
            || self.max_catchup_rate <= 0.0
            || self.max_catchup_rate > 0.5
        {
            return Err(PhaseSyncError::InvalidConfig {
                field: "max_catchup_rate".to_string(),
                detail: "最大追赶速率比例必须位于 (0.0, 0.5] 之间".to_string(),
            });
        }
        if !self.proportional_gain.is_finite()
            || self.proportional_gain <= 0.0
            || self.proportional_gain > 5.0
        {
            return Err(PhaseSyncError::InvalidConfig {
                field: "proportional_gain".to_string(),
                detail: "比例追赶增益必须位于 (0.0, 5.0] 之间".to_string(),
            });
        }
        if !self.hard_snap_threshold_beats.is_finite()
            || self.hard_snap_threshold_beats <= self.deadband_beats
            || self.hard_snap_threshold_beats > self.default_quantum * 0.5
        {
            return Err(PhaseSyncError::InvalidConfig {
                field: "hard_snap_threshold_beats".to_string(),
                detail: "硬跳转阈值必须大于死区且不超过半个量子周期".to_string(),
            });
        }
        if !self.max_jitter_us.is_finite() || self.max_jitter_us <= 0.0 {
            return Err(PhaseSyncError::InvalidConfig {
                field: "max_jitter_us".to_string(),
                detail: "最大允许抖动阈值必须为正有限微秒数".to_string(),
            });
        }
        if self.jitter_window_samples == 0 {
            return Err(PhaseSyncError::InvalidConfig {
                field: "jitter_window_samples".to_string(),
                detail: "抖动统计窗口采样数必须大于 0".to_string(),
            });
        }
        if self.proposal_ttl_us <= 0 {
            return Err(PhaseSyncError::InvalidConfig {
                field: "proposal_ttl_us".to_string(),
                detail: "速度提议有效期必须大于 0 微秒".to_string(),
            });
        }
        if self.min_peer_quorum == 0 {
            return Err(PhaseSyncError::InvalidConfig {
                field: "min_peer_quorum".to_string(),
                detail: "法定仲裁节点数至少为 1".to_string(),
            });
        }
        Ok(())
    }

    pub fn validate_bpm(&self, bpm: f64) -> Result<(), PhaseSyncError> {
        if !bpm.is_finite() || bpm < self.min_bpm || bpm > self.max_bpm {
            return Err(PhaseSyncError::InvalidBpm {
                value: bpm,
                min: self.min_bpm,
                max: self.max_bpm,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockPoint {
    pub time_us: i64,
    pub beat: f64,
    pub bpm: f64,
}

impl ClockPoint {
    pub fn new(
        time_us: i64,
        beat: f64,
        bpm: f64,
        cfg: &PhaseSyncConfig,
    ) -> Result<Self, PhaseSyncError> {
        if time_us < 0 {
            return Err(PhaseSyncError::InvalidTimestamp { time_us });
        }
        if !beat.is_finite() {
            return Err(PhaseSyncError::InvalidPhase { value: beat });
        }
        cfg.validate_bpm(bpm)?;
        Ok(Self { time_us, beat, bpm })
    }

    pub fn advance(&self, dt_us: i64) -> Result<Self, PhaseSyncError> {
        if dt_us <= 0 {
            return Err(PhaseSyncError::InvalidDuration { dt_us });
        }
        let delta_beats = (dt_us as f64) * self.bpm / US_PER_MINUTE;
        let next_time = self.time_us.saturating_add(dt_us);
        Ok(Self {
            time_us: next_time,
            beat: self.beat + delta_beats,
            bpm: self.bpm,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuantumGrid {
    quantum: f64,
}

impl QuantumGrid {
    pub fn new(quantum: f64) -> Result<Self, PhaseSyncError> {
        if !quantum.is_finite() || quantum < MIN_ALLOWED_QUANTUM || quantum > MAX_ALLOWED_QUANTUM {
            return Err(PhaseSyncError::InvalidQuantum { value: quantum });
        }
        Ok(Self { quantum })
    }

    pub fn quantum(&self) -> f64 {
        self.quantum
    }

    pub fn wrap_phase(&self, beat: f64) -> Result<f64, PhaseSyncError> {
        if !beat.is_finite() {
            return Err(PhaseSyncError::InvalidPhase { value: beat });
        }
        let wrapped = beat.rem_euclid(self.quantum);
        if (wrapped - self.quantum).abs() < EPSILON {
            Ok(0.0)
        } else {
            Ok(wrapped)
        }
    }

    pub fn phase_error(&self, local_beat: f64, remote_beat: f64) -> Result<f64, PhaseSyncError> {
        let local_phase = self.wrap_phase(local_beat)?;
        let remote_phase = self.wrap_phase(remote_beat)?;
        let half = self.quantum * 0.5;
        let mut diff = remote_phase - local_phase;
        if diff >= half {
            diff -= self.quantum;
        } else if diff < -half {
            diff += self.quantum;
        }
        Ok(diff)
    }

    pub fn align_to_next_boundary(&self, beat: f64) -> Result<f64, PhaseSyncError> {
        let phase = self.wrap_phase(beat)?;
        if phase.abs() < EPSILON {
            Ok(beat)
        } else {
            Ok(beat + (self.quantum - phase))
        }
    }

    pub fn align_to_nearest_boundary(&self, beat: f64) -> Result<f64, PhaseSyncError> {
        let phase = self.wrap_phase(beat)?;
        let half = self.quantum * 0.5;
        if phase <= half {
            Ok(beat - phase)
        } else {
            Ok(beat + (self.quantum - phase))
        }
    }

    pub fn beats_until_next_boundary(&self, beat: f64) -> Result<f64, PhaseSyncError> {
        let phase = self.wrap_phase(beat)?;
        if phase.abs() < EPSILON {
            Ok(0.0)
        } else {
            Ok(self.quantum - phase)
        }
    }

    pub fn cycle_and_phase(&self, beat: f64) -> Result<(i64, f64), PhaseSyncError> {
        if !beat.is_finite() {
            return Err(PhaseSyncError::InvalidPhase { value: beat });
        }
        let cycle = (beat / self.quantum).floor() as i64;
        let phase = self.wrap_phase(beat)?;
        Ok((cycle, phase))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatchUpMode {
    Locked,
    SoftSlew,
    HardSnap,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PhaseCatchUpPlan {
    pub phase_error_beats: f64,
    pub mode: CatchUpMode,
    pub tempo_multiplier: f64,
    pub effective_bpm: f64,
    pub step_correction_beats: f64,
    pub estimated_lock_us: u64,
    pub next_beat: f64,
}

pub fn compute_catch_up_plan(
    local: &ClockPoint,
    remote_phase_beat: f64,
    grid: &QuantumGrid,
    cfg: &PhaseSyncConfig,
    dt_us: i64,
) -> Result<PhaseCatchUpPlan, PhaseSyncError> {
    cfg.validate()?;
    cfg.validate_bpm(local.bpm)?;
    if local.time_us < 0 {
        return Err(PhaseSyncError::InvalidTimestamp {
            time_us: local.time_us,
        });
    }
    if dt_us <= 0 {
        return Err(PhaseSyncError::InvalidDuration { dt_us });
    }
    let error = grid.phase_error(local.beat, remote_phase_beat)?;
    let abs_error = error.abs();
    let dt_min = (dt_us as f64) / US_PER_MINUTE;
    let base_advance = local.bpm * dt_min;

    if abs_error <= cfg.deadband_beats {
        return Ok(PhaseCatchUpPlan {
            phase_error_beats: error,
            mode: CatchUpMode::Locked,
            tempo_multiplier: 1.0,
            effective_bpm: local.bpm,
            step_correction_beats: 0.0,
            estimated_lock_us: 0,
            next_beat: local.beat + base_advance,
        });
    }

    if abs_error >= cfg.hard_snap_threshold_beats {
        let snapped_beat = local.beat + error + base_advance;
        return Ok(PhaseCatchUpPlan {
            phase_error_beats: error,
            mode: CatchUpMode::HardSnap,
            tempo_multiplier: 1.0,
            effective_bpm: local.bpm,
            step_correction_beats: error,
            estimated_lock_us: 0,
            next_beat: snapped_beat,
        });
    }

    let raw_rate = error * cfg.proportional_gain;
    let clamped_rate = raw_rate.clamp(-cfg.max_catchup_rate, cfg.max_catchup_rate);
    let multiplier = 1.0 + clamped_rate;
    let effective_bpm = (local.bpm * multiplier).clamp(cfg.min_bpm, cfg.max_bpm);
    let raw_correction = (effective_bpm - local.bpm) * dt_min;
    let step_correction = if error > 0.0 {
        raw_correction.min(error)
    } else {
        raw_correction.max(error)
    };
    let abs_correction_per_us = (effective_bpm - local.bpm).abs() / US_PER_MINUTE;
    let estimated_lock_us = if abs_correction_per_us > EPSILON {
        (abs_error / abs_correction_per_us).ceil() as u64
    } else {
        0
    };
    let next_beat = local.beat + base_advance + step_correction;

    Ok(PhaseCatchUpPlan {
        phase_error_beats: error,
        mode: CatchUpMode::SoftSlew,
        tempo_multiplier: multiplier,
        effective_bpm,
        step_correction_beats: step_correction,
        estimated_lock_us,
        next_beat,
    })
}

pub fn simulate_catch_up_trajectory(
    start_beat: f64,
    base_bpm: f64,
    target_phase_beat: f64,
    grid: &QuantumGrid,
    cfg: &PhaseSyncConfig,
    step_us: i64,
    steps: usize,
) -> Result<Vec<PhaseCatchUpPlan>, PhaseSyncError> {
    if steps == 0 {
        return Err(PhaseSyncError::InvalidStepCount { steps });
    }
    cfg.validate()?;
    cfg.validate_bpm(base_bpm)?;
    if step_us <= 0 {
        return Err(PhaseSyncError::InvalidDuration { dt_us: step_us });
    }
    let mut local = ClockPoint::new(0, start_beat, base_bpm, cfg)?;
    let mut target = ClockPoint::new(0, target_phase_beat, base_bpm, cfg)?;
    let mut results = Vec::with_capacity(steps);

    for _ in 0..steps {
        let plan = compute_catch_up_plan(&local, target.beat, grid, cfg, step_us)?;
        local = ClockPoint {
            time_us: local.time_us.saturating_add(step_us),
            beat: plan.next_beat,
            bpm: base_bpm,
        };
        target = target.advance(step_us)?;
        results.push(plan);
    }

    Ok(results)
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoProposal {
    pub peer_id: String,
    pub sequence: u64,
    pub proposed_bpm: f64,
    pub timestamp_us: i64,
    pub priority: u16,
    pub confidence: f64,
}

impl TempoProposal {
    pub fn validate(&self, cfg: &PhaseSyncConfig) -> Result<(), PhaseSyncError> {
        validate_peer_id(&self.peer_id)?;
        cfg.validate_bpm(self.proposed_bpm)?;
        if self.timestamp_us < 0 {
            return Err(PhaseSyncError::InvalidTimestamp {
                time_us: self.timestamp_us,
            });
        }
        if !self.confidence.is_finite() || self.confidence <= 0.0 || self.confidence > 1.0 {
            return Err(PhaseSyncError::InvalidConfig {
                field: "confidence".to_string(),
                detail: "提议置信度必须位于 (0.0, 1.0] 之间".to_string(),
            });
        }
        Ok(())
    }
}

fn validate_peer_id(peer_id: &str) -> Result<(), PhaseSyncError> {
    if peer_id.is_empty()
        || peer_id.len() > MAX_PEER_ID_LEN
        || peer_id.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(PhaseSyncError::InvalidPeerId {
            peer_id: peer_id.to_string(),
        });
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempoArbitrationMode {
    LatestTimestamp,
    HighestPriority,
    WeightedMedian,
    QuorumConsensus,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoArbitrationDecision {
    pub selected_bpm: f64,
    pub winning_peer_id: Option<String>,
    pub accepted_count: usize,
    pub rejected_count: usize,
    pub quorum_met: bool,
    pub mode: TempoArbitrationMode,
    pub delta_from_current_bpm: f64,
}

fn cmp_f64_total(a: f64, b: f64) -> Ordering {
    a.total_cmp(&b)
}

fn compute_weighted_median(items: &[(f64, f64)]) -> f64 {
    let mut sorted: Vec<(f64, f64)> = items.to_vec();
    sorted.sort_by(|a, b| cmp_f64_total(a.0, b.0));
    let total_weight: f64 = sorted.iter().map(|item| item.1).sum();
    let half_weight = total_weight * 0.5;
    let mut acc = 0.0;
    for (bpm, weight) in &sorted {
        acc += *weight;
        if acc >= half_weight {
            return *bpm;
        }
    }
    match sorted.last() {
        Some(item) => item.0,
        None => 0.0,
    }
}

pub fn arbitrate_tempo_proposals(
    current_bpm: f64,
    now_us: i64,
    proposals: &[TempoProposal],
    mode: TempoArbitrationMode,
    cfg: &PhaseSyncConfig,
) -> Result<TempoArbitrationDecision, PhaseSyncError> {
    cfg.validate()?;
    cfg.validate_bpm(current_bpm)?;
    if now_us < 0 {
        return Err(PhaseSyncError::InvalidTimestamp { time_us: now_us });
    }
    if proposals.is_empty() {
        return Err(PhaseSyncError::EmptyProposals);
    }

    let mut latest_by_peer: BTreeMap<String, TempoProposal> = BTreeMap::new();
    let mut rejected_count = 0usize;

    for proposal in proposals {
        proposal.validate(cfg)?;
        if let Some(prev) = latest_by_peer.get(&proposal.peer_id) {
            if proposal.sequence < prev.sequence {
                return Err(PhaseSyncError::SequenceRegression {
                    peer_id: proposal.peer_id.clone(),
                    previous: prev.sequence,
                    current: proposal.sequence,
                });
            }
            if proposal.sequence == prev.sequence {
                return Err(PhaseSyncError::DuplicatePeerProposal {
                    peer_id: proposal.peer_id.clone(),
                });
            }
        }
        latest_by_peer.insert(proposal.peer_id.clone(), proposal.clone());
    }

    let mut fresh: Vec<TempoProposal> = Vec::new();
    for proposal in latest_by_peer.into_values() {
        let age = now_us.saturating_sub(proposal.timestamp_us);
        if proposal.timestamp_us <= now_us && age <= cfg.proposal_ttl_us {
            fresh.push(proposal);
        } else {
            rejected_count += 1;
        }
    }

    if fresh.is_empty() {
        return Err(PhaseSyncError::NoValidProposals);
    }

    let accepted_count = fresh.len();
    let quorum_met = accepted_count >= cfg.min_peer_quorum;

    let (selected_bpm, winning_peer_id) = match mode {
        TempoArbitrationMode::LatestTimestamp => {
            fresh.sort_by(|a, b| {
                b.timestamp_us
                    .cmp(&a.timestamp_us)
                    .then_with(|| b.priority.cmp(&a.priority))
                    .then_with(|| a.peer_id.cmp(&b.peer_id))
            });
            let winner = &fresh[0];
            (winner.proposed_bpm, Some(winner.peer_id.clone()))
        }
        TempoArbitrationMode::HighestPriority => {
            fresh.sort_by(|a, b| {
                b.priority
                    .cmp(&a.priority)
                    .then_with(|| b.timestamp_us.cmp(&a.timestamp_us))
                    .then_with(|| a.peer_id.cmp(&b.peer_id))
            });
            let winner = &fresh[0];
            (winner.proposed_bpm, Some(winner.peer_id.clone()))
        }
        TempoArbitrationMode::WeightedMedian => {
            let weighted: Vec<(f64, f64)> = fresh
                .iter()
                .map(|p| {
                    let priority_weight = 1.0 + f64::from(p.priority) * 0.1;
                    (p.proposed_bpm, p.confidence * priority_weight)
                })
                .collect();
            (compute_weighted_median(&weighted), None)
        }
        TempoArbitrationMode::QuorumConsensus => {
            if !quorum_met {
                (current_bpm, None)
            } else {
                let weighted: Vec<(f64, f64)> = fresh
                    .iter()
                    .map(|p| (p.proposed_bpm, p.confidence))
                    .collect();
                (compute_weighted_median(&weighted), None)
            }
        }
    };

    let clamped_bpm = selected_bpm.clamp(cfg.min_bpm, cfg.max_bpm);
    Ok(TempoArbitrationDecision {
        selected_bpm: clamped_bpm,
        winning_peer_id,
        accepted_count,
        rejected_count,
        quorum_met,
        mode,
        delta_from_current_bpm: clamped_bpm - current_bpm,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JitterSample {
    pub seq: u64,
    pub sent_us: i64,
    pub received_us: i64,
    pub remote_beat: f64,
    pub local_beat: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JitterStatus {
    Stable,
    Warning,
    Exceeded,
}

#[derive(Clone, Debug, PartialEq)]
pub struct JitterReport {
    pub sample_count: usize,
    pub mean_offset_us: f64,
    pub max_abs_offset_us: f64,
    pub rms_jitter_us: f64,
    pub p95_abs_offset_us: f64,
    pub max_phase_drift_beats: f64,
    pub drift_rate_ppm: f64,
    pub status: JitterStatus,
}

pub fn evaluate_jitter_tolerance(
    samples: &[JitterSample],
    bpm: f64,
    grid: &QuantumGrid,
    cfg: &PhaseSyncConfig,
) -> Result<JitterReport, PhaseSyncError> {
    cfg.validate()?;
    cfg.validate_bpm(bpm)?;
    if samples.is_empty() {
        return Err(PhaseSyncError::EmptyJitterSamples);
    }

    for pair in samples.windows(2) {
        if pair[1].seq <= pair[0].seq {
            return Err(PhaseSyncError::JitterSampleOrderError {
                previous_seq: pair[0].seq,
                current_seq: pair[1].seq,
            });
        }
    }

    let window_start = samples.len().saturating_sub(cfg.jitter_window_samples);
    let active = &samples[window_start..];
    let mut offsets = Vec::with_capacity(active.len());
    let mut abs_offsets = Vec::with_capacity(active.len());
    let mut max_phase_drift_beats = 0.0_f64;

    for sample in active {
        if sample.sent_us < 0 {
            return Err(PhaseSyncError::InvalidTimestamp {
                time_us: sample.sent_us,
            });
        }
        if sample.received_us < 0 {
            return Err(PhaseSyncError::InvalidTimestamp {
                time_us: sample.received_us,
            });
        }
        let offset = (sample.received_us - sample.sent_us) as f64;
        offsets.push(offset);
        abs_offsets.push(offset.abs());
        let phase_err = grid
            .phase_error(sample.local_beat, sample.remote_beat)?
            .abs();
        if phase_err > max_phase_drift_beats {
            max_phase_drift_beats = phase_err;
        }
    }

    let count_f64 = active.len() as f64;
    let sum_offset: f64 = offsets.iter().sum();
    let mean_offset_us = sum_offset / count_f64;
    let variance: f64 = offsets
        .iter()
        .map(|v| {
            let d = *v - mean_offset_us;
            d * d
        })
        .sum::<f64>()
        / count_f64;
    let rms_jitter_us = variance.sqrt();

    abs_offsets.sort_by(|a, b| cmp_f64_total(*a, *b));
    let max_abs_offset_us = match abs_offsets.last() {
        Some(v) => *v,
        None => 0.0,
    };
    let p95_index = (((active.len() - 1) as f64) * 0.95).ceil() as usize;
    let p95_abs_offset_us = match abs_offsets.get(p95_index) {
        Some(v) => *v,
        None => max_abs_offset_us,
    };

    let drift_rate_ppm = if active.len() >= 2 {
        let first = &active[0];
        let last = &active[active.len() - 1];
        let elapsed_us = (last.sent_us - first.sent_us) as f64;
        if elapsed_us > EPSILON {
            let first_offset = (first.received_us - first.sent_us) as f64;
            let last_offset = (last.received_us - last.sent_us) as f64;
            ((last_offset - first_offset) / elapsed_us) * 1_000_000.0
        } else {
            0.0
        }
    } else {
        0.0
    };

    let status = if rms_jitter_us > cfg.max_jitter_us || max_abs_offset_us > cfg.max_jitter_us * 2.0
    {
        JitterStatus::Exceeded
    } else if rms_jitter_us > cfg.max_jitter_us * 0.75 {
        JitterStatus::Warning
    } else {
        JitterStatus::Stable
    };

    Ok(JitterReport {
        sample_count: active.len(),
        mean_offset_us,
        max_abs_offset_us,
        rms_jitter_us,
        p95_abs_offset_us,
        max_phase_drift_beats,
        drift_rate_ppm,
        status,
    })
}

pub fn ensure_jitter_within_tolerance(
    samples: &[JitterSample],
    bpm: f64,
    grid: &QuantumGrid,
    cfg: &PhaseSyncConfig,
) -> Result<JitterReport, PhaseSyncError> {
    let report = evaluate_jitter_tolerance(samples, bpm, grid, cfg)?;
    if report.status == JitterStatus::Exceeded {
        return Err(PhaseSyncError::JitterToleranceExceeded {
            rms_jitter_us: report.rms_jitter_us,
            max_jitter_us: cfg.max_jitter_us,
        });
    }
    Ok(report)
}

#[derive(Clone, Debug, PartialEq)]
pub struct PhaseSyncSnapshot {
    pub quantum: f64,
    pub active_bpm: f64,
    pub peers: BTreeMap<String, TempoProposal>,
    pub jitter_status: JitterStatus,
}

impl PhaseSyncSnapshot {
    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        feed_f64(&mut hash, self.quantum);
        feed_f64(&mut hash, self.active_bpm);
        let status_code = match self.jitter_status {
            JitterStatus::Stable => 1_u8,
            JitterStatus::Warning => 2_u8,
            JitterStatus::Exceeded => 3_u8,
        };
        feed_bytes(&mut hash, &[status_code]);
        for (peer_id, prop) in &self.peers {
            feed_bytes(&mut hash, peer_id.as_bytes());
            feed_bytes(&mut hash, &prop.sequence.to_le_bytes());
            feed_f64(&mut hash, prop.proposed_bpm);
            feed_bytes(&mut hash, &prop.timestamp_us.to_le_bytes());
            feed_bytes(&mut hash, &prop.priority.to_le_bytes());
            feed_f64(&mut hash, prop.confidence);
        }
        hash
    }
}

fn feed_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn feed_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    feed_bytes(hash, &normalized.to_bits().to_le_bytes());
}

#[cfg(test)]
mod tests;
