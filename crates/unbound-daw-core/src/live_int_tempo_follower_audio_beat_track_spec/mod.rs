use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug, PartialEq)]
pub enum TempoFollowerSpecError {
    InvalidBpmRange {
        min_bpm: f64,
        max_bpm: f64,
    },
    InvalidConfidenceThreshold {
        field: &'static str,
        value: f64,
    },
    InvalidWindowSize {
        size: usize,
    },
    InvalidSample {
        reason: &'static str,
    },
    InvalidOctaveRatio {
        tolerance: f64,
    },
    InvalidStepDuration {
        timestamp_ms: u64,
        previous_ms: u64,
    },
    InvalidFallbackBpm {
        bpm: f64,
        min_bpm: f64,
        max_bpm: f64,
    },
    InvalidHysteresisCount {
        field: &'static str,
        value: usize,
    },
    InvalidSmoothingFactor {
        value: f64,
    },
}

impl fmt::Display for TempoFollowerSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBpmRange { min_bpm, max_bpm } => {
                write!(
                    f,
                    "速度范围配置无效，最小值 {min_bpm} 必须小于最大值 {max_bpm} 且均为有限正数"
                )
            }
            Self::InvalidConfidenceThreshold { field, value } => {
                write!(
                    f,
                    "置信度阈值 {field} 无效，当前值 {value} 超出 [0.0, 1.0] 范围"
                )
            }
            Self::InvalidWindowSize { size } => {
                write!(
                    f,
                    "锁定窗口长度无效，当前值 {size} 必须位于 [2, 256] 范围内"
                )
            }
            Self::InvalidSample { reason } => {
                write!(f, "节拍观测采样无效：{reason}")
            }
            Self::InvalidOctaveRatio { tolerance } => {
                write!(
                    f,
                    "倍速半速容差无效，当前值 {tolerance} 必须位于 (0.0, 0.25] 范围内"
                )
            }
            Self::InvalidStepDuration {
                timestamp_ms,
                previous_ms,
            } => {
                write!(
                    f,
                    "采样时间戳不可回退，当前 {timestamp_ms} 毫秒小于上一帧 {previous_ms} 毫秒"
                )
            }
            Self::InvalidFallbackBpm {
                bpm,
                min_bpm,
                max_bpm,
            } => {
                write!(
                    f,
                    "回退速度无效，当前值 {bpm} 超出允许范围 [{min_bpm}, {max_bpm}]"
                )
            }
            Self::InvalidHysteresisCount { field, value } => {
                write!(f, "状态迟滞计数 {field} 无效，当前值 {value} 必须大于 0")
            }
            Self::InvalidSmoothingFactor { value } => {
                write!(f, "平滑系数无效，当前值 {value} 必须位于 (0.0, 1.0] 范围内")
            }
        }
    }
}

impl core::error::Error for TempoFollowerSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FollowerMode {
    Tracking,
    Locked,
    HoldLastGood,
    ManualFallback,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OctaveGuardAction {
    Accepted,
    CorrectedHalf,
    CorrectedDouble,
    RejectedOutlier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FallbackReason {
    None,
    LowConfidence,
    SignalDropout,
    ExcessiveJitter,
    OctaveJumpRejected,
    ManualOverride,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeatConfidenceBand {
    High,
    Medium,
    Low,
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TempoEventKind {
    SampleAccepted,
    OctaveCorrected,
    SampleRejected,
    LockAcquired,
    LockReleased,
    FallbackEntered,
    FallbackRecovered,
    ManualOverrideApplied,
    ManualOverrideCleared,
    Reset,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoFollowerConfig {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub default_bpm: f64,
    pub lock_window_beats: usize,
    pub lock_tolerance_bpm: f64,
    pub lock_acquire_confidence: f64,
    pub lock_release_confidence: f64,
    pub lock_acquire_consecutive: usize,
    pub fallback_confidence_threshold: f64,
    pub fallback_hold_ms: u64,
    pub recovery_confidence_threshold: f64,
    pub recovery_consecutive: usize,
    pub octave_ratio_tolerance: f64,
    pub smoothing_alpha: f64,
    pub max_slew_bpm_per_beat: f64,
    pub max_jitter_ratio: f64,
    pub max_audit_events: usize,
}

impl Default for TempoFollowerConfig {
    fn default() -> Self {
        Self {
            min_bpm: 40.0,
            max_bpm: 240.0,
            default_bpm: 120.0,
            lock_window_beats: 8,
            lock_tolerance_bpm: 1.5,
            lock_acquire_confidence: 0.78,
            lock_release_confidence: 0.45,
            lock_acquire_consecutive: 4,
            fallback_confidence_threshold: 0.35,
            fallback_hold_ms: 2500,
            recovery_confidence_threshold: 0.65,
            recovery_consecutive: 3,
            octave_ratio_tolerance: 0.08,
            smoothing_alpha: 0.25,
            max_slew_bpm_per_beat: 6.0,
            max_jitter_ratio: 0.12,
            max_audit_events: 128,
        }
    }
}

impl TempoFollowerConfig {
    pub fn validate(&self) -> Result<(), TempoFollowerSpecError> {
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm <= 0.0
            || self.min_bpm >= self.max_bpm
        {
            return Err(TempoFollowerSpecError::InvalidBpmRange {
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        if !self.default_bpm.is_finite()
            || self.default_bpm < self.min_bpm
            || self.default_bpm > self.max_bpm
        {
            return Err(TempoFollowerSpecError::InvalidFallbackBpm {
                bpm: self.default_bpm,
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        if self.lock_window_beats < 2 || self.lock_window_beats > 256 {
            return Err(TempoFollowerSpecError::InvalidWindowSize {
                size: self.lock_window_beats,
            });
        }
        if !self.lock_tolerance_bpm.is_finite() || self.lock_tolerance_bpm <= 0.0 {
            return Err(TempoFollowerSpecError::InvalidSample {
                reason: "锁定容差必须为有限正数",
            });
        }
        validate_unit_threshold("lock_acquire_confidence", self.lock_acquire_confidence)?;
        validate_unit_threshold("lock_release_confidence", self.lock_release_confidence)?;
        validate_unit_threshold(
            "fallback_confidence_threshold",
            self.fallback_confidence_threshold,
        )?;
        validate_unit_threshold(
            "recovery_confidence_threshold",
            self.recovery_confidence_threshold,
        )?;
        if self.lock_release_confidence >= self.lock_acquire_confidence {
            return Err(TempoFollowerSpecError::InvalidConfidenceThreshold {
                field: "lock_release_confidence",
                value: self.lock_release_confidence,
            });
        }
        if self.fallback_confidence_threshold >= self.recovery_confidence_threshold {
            return Err(TempoFollowerSpecError::InvalidConfidenceThreshold {
                field: "fallback_confidence_threshold",
                value: self.fallback_confidence_threshold,
            });
        }
        if self.lock_acquire_consecutive == 0 {
            return Err(TempoFollowerSpecError::InvalidHysteresisCount {
                field: "lock_acquire_consecutive",
                value: self.lock_acquire_consecutive,
            });
        }
        if self.recovery_consecutive == 0 {
            return Err(TempoFollowerSpecError::InvalidHysteresisCount {
                field: "recovery_consecutive",
                value: self.recovery_consecutive,
            });
        }
        if !self.octave_ratio_tolerance.is_finite()
            || self.octave_ratio_tolerance <= 0.0
            || self.octave_ratio_tolerance > 0.25
        {
            return Err(TempoFollowerSpecError::InvalidOctaveRatio {
                tolerance: self.octave_ratio_tolerance,
            });
        }
        if !self.smoothing_alpha.is_finite()
            || self.smoothing_alpha <= 0.0
            || self.smoothing_alpha > 1.0
        {
            return Err(TempoFollowerSpecError::InvalidSmoothingFactor {
                value: self.smoothing_alpha,
            });
        }
        if !self.max_slew_bpm_per_beat.is_finite() || self.max_slew_bpm_per_beat <= 0.0 {
            return Err(TempoFollowerSpecError::InvalidSample {
                reason: "单拍最大速度变化率必须为有限正数",
            });
        }
        if !self.max_jitter_ratio.is_finite()
            || self.max_jitter_ratio <= 0.0
            || self.max_jitter_ratio >= 1.0
        {
            return Err(TempoFollowerSpecError::InvalidSample {
                reason: "最大允许抖动比例必须位于 (0.0, 1.0) 范围内",
            });
        }
        if self.max_audit_events == 0 {
            return Err(TempoFollowerSpecError::InvalidHysteresisCount {
                field: "max_audit_events",
                value: self.max_audit_events,
            });
        }
        Ok(())
    }
}

fn validate_unit_threshold(field: &'static str, value: f64) -> Result<(), TempoFollowerSpecError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(TempoFollowerSpecError::InvalidConfidenceThreshold { field, value });
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct BeatObservation {
    pub timestamp_ms: u64,
    pub raw_bpm: f64,
    pub confidence: f64,
    pub onset_strength: f64,
    pub source_id: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoStepDecision {
    pub output_bpm: f64,
    pub mode: FollowerMode,
    pub octave_action: OctaveGuardAction,
    pub fallback_reason: FallbackReason,
    pub confidence_band: BeatConfidenceBand,
    pub window_fill_ratio: f64,
    pub stability_score: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoAuditEvent {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub kind: TempoEventKind,
    pub raw_bpm: f64,
    pub applied_bpm: f64,
    pub confidence: f64,
    pub mode: FollowerMode,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourceTrackStats {
    pub observed_count: u64,
    pub accepted_count: u64,
    pub octave_corrected_count: u64,
    pub last_bpm: f64,
    pub last_confidence: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LockWindowSummary {
    pub sample_count: usize,
    pub capacity: usize,
    pub mean_bpm: f64,
    pub median_bpm: f64,
    pub std_dev_bpm: f64,
    pub is_stable: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FallbackPolicyState {
    pub active_reason: FallbackReason,
    pub hold_started_ms: Option<u64>,
    pub elapsed_hold_ms: u64,
    pub low_conf_streak: usize,
    pub recovery_streak: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoFollowerSnapshot {
    pub mode: FollowerMode,
    pub effective_bpm: f64,
    pub locked_bpm: Option<f64>,
    pub fallback_bpm: f64,
    pub confidence: f64,
    pub confidence_band: BeatConfidenceBand,
    pub fallback_reason: FallbackReason,
    pub window_mean_bpm: f64,
    pub window_std_bpm: f64,
    pub accepted_count: u64,
    pub octave_corrected_count: u64,
    pub rejected_count: u64,
    pub fallback_entry_count: u64,
    pub fallback_state: FallbackPolicyState,
    pub source_stats: BTreeMap<String, SourceTrackStats>,
}

pub fn classify_confidence(confidence: f64, config: &TempoFollowerConfig) -> BeatConfidenceBand {
    if !confidence.is_finite() || confidence < config.fallback_confidence_threshold {
        BeatConfidenceBand::Lost
    } else if confidence < config.lock_release_confidence {
        BeatConfidenceBand::Low
    } else if confidence < config.lock_acquire_confidence {
        BeatConfidenceBand::Medium
    } else {
        BeatConfidenceBand::High
    }
}

pub fn evaluate_octave_guard(
    raw_bpm: f64,
    reference_bpm: f64,
    config: &TempoFollowerConfig,
) -> (f64, OctaveGuardAction) {
    if !raw_bpm.is_finite() || raw_bpm <= 0.0 || !reference_bpm.is_finite() || reference_bpm <= 0.0
    {
        return (reference_bpm, OctaveGuardAction::RejectedOutlier);
    }

    let ratio = raw_bpm / reference_bpm;
    let tol = config.octave_ratio_tolerance;

    let half_candidate = raw_bpm * 0.5;
    if (ratio - 2.0).abs() <= tol * 2.0
        && half_candidate >= config.min_bpm
        && half_candidate <= config.max_bpm
    {
        return (half_candidate, OctaveGuardAction::CorrectedHalf);
    }

    let double_candidate = raw_bpm * 2.0;
    if (ratio - 0.5).abs() <= tol * 0.5
        && double_candidate >= config.min_bpm
        && double_candidate <= config.max_bpm
    {
        return (double_candidate, OctaveGuardAction::CorrectedDouble);
    }

    if raw_bpm < config.min_bpm || raw_bpm > config.max_bpm {
        return (reference_bpm, OctaveGuardAction::RejectedOutlier);
    }

    let max_deviation = (config.max_jitter_ratio * 2.5).max(0.25);
    if (ratio - 1.0).abs() > max_deviation {
        return (reference_bpm, OctaveGuardAction::RejectedOutlier);
    }

    (raw_bpm, OctaveGuardAction::Accepted)
}

pub fn compute_median_bpm(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mid = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        Some((sorted[mid - 1] + sorted[mid]) * 0.5)
    } else {
        Some(sorted[mid])
    }
}

pub fn compute_std_dev(values: &[f64], mean: f64) -> f64 {
    if values.len() < 2 || !mean.is_finite() {
        return 0.0;
    }
    let mut sum_sq = 0.0;
    let mut count = 0usize;
    for &v in values {
        if v.is_finite() {
            let diff = v - mean;
            sum_sq += diff * diff;
            count += 1;
        }
    }
    if count < 2 {
        0.0
    } else {
        (sum_sq / count as f64).sqrt()
    }
}

pub fn clamp_slew(current: f64, target: f64, max_step: f64) -> f64 {
    if !current.is_finite() || !target.is_finite() || !max_step.is_finite() || max_step <= 0.0 {
        return current;
    }
    let delta = target - current;
    if delta > max_step {
        current + max_step
    } else if delta < -max_step {
        current - max_step
    } else {
        target
    }
}

#[derive(Clone, Debug)]
pub struct TempoFollowerSpecEngine {
    config: TempoFollowerConfig,
    mode: FollowerMode,
    effective_bpm: f64,
    locked_bpm: Option<f64>,
    fallback_bpm: f64,
    last_confidence: f64,
    last_timestamp_ms: Option<u64>,
    window: VecDeque<f64>,
    lock_streak: usize,
    low_conf_streak: usize,
    recovery_streak: usize,
    hold_started_ms: Option<u64>,
    active_fallback_reason: FallbackReason,
    accepted_count: u64,
    octave_corrected_count: u64,
    rejected_count: u64,
    fallback_entry_count: u64,
    next_event_seq: u64,
    audit_events: Vec<TempoAuditEvent>,
    source_stats: BTreeMap<String, SourceTrackStats>,
}

impl TempoFollowerSpecEngine {
    pub fn new(config: TempoFollowerConfig) -> Result<Self, TempoFollowerSpecError> {
        config.validate()?;
        let default_bpm = config.default_bpm;
        Ok(Self {
            config,
            mode: FollowerMode::Tracking,
            effective_bpm: default_bpm,
            locked_bpm: None,
            fallback_bpm: default_bpm,
            last_confidence: 0.0,
            last_timestamp_ms: None,
            window: VecDeque::new(),
            lock_streak: 0,
            low_conf_streak: 0,
            recovery_streak: 0,
            hold_started_ms: None,
            active_fallback_reason: FallbackReason::None,
            accepted_count: 0,
            octave_corrected_count: 0,
            rejected_count: 0,
            fallback_entry_count: 0,
            next_event_seq: 1,
            audit_events: Vec::new(),
            source_stats: BTreeMap::new(),
        })
    }

    pub fn set_manual_fallback_bpm(
        &mut self,
        bpm: f64,
        timestamp_ms: u64,
    ) -> Result<(), TempoFollowerSpecError> {
        if !bpm.is_finite() || bpm < self.config.min_bpm || bpm > self.config.max_bpm {
            return Err(TempoFollowerSpecError::InvalidFallbackBpm {
                bpm,
                min_bpm: self.config.min_bpm,
                max_bpm: self.config.max_bpm,
            });
        }
        if let Some(prev) = self.last_timestamp_ms
            && timestamp_ms < prev
        {
            return Err(TempoFollowerSpecError::InvalidStepDuration {
                timestamp_ms,
                previous_ms: prev,
            });
        }
        self.last_timestamp_ms = Some(timestamp_ms);
        self.fallback_bpm = bpm;
        self.effective_bpm = bpm;
        self.locked_bpm = None;
        self.mode = FollowerMode::ManualFallback;
        self.active_fallback_reason = FallbackReason::ManualOverride;
        self.hold_started_ms = Some(timestamp_ms);
        self.fallback_entry_count += 1;
        self.record_event(
            timestamp_ms,
            TempoEventKind::ManualOverrideApplied,
            bpm,
            bpm,
            self.last_confidence,
            String::from("已启用手动回退速度覆盖"),
        );
        Ok(())
    }

    pub fn clear_manual_override(&mut self, timestamp_ms: u64) {
        if self.mode == FollowerMode::ManualFallback {
            self.mode = FollowerMode::Tracking;
            self.active_fallback_reason = FallbackReason::None;
            self.hold_started_ms = None;
            self.recovery_streak = 0;
            self.low_conf_streak = 0;
            self.lock_streak = 0;
            self.record_event(
                timestamp_ms,
                TempoEventKind::ManualOverrideCleared,
                self.effective_bpm,
                self.effective_bpm,
                self.last_confidence,
                String::from("已解除手动回退速度覆盖，恢复自动跟踪"),
            );
        }
    }

    pub fn observe(
        &mut self,
        obs: BeatObservation,
    ) -> Result<TempoStepDecision, TempoFollowerSpecError> {
        if !obs.raw_bpm.is_finite() || obs.raw_bpm <= 0.0 {
            return Err(TempoFollowerSpecError::InvalidSample {
                reason: "观测速度必须为有限正数",
            });
        }
        if !obs.confidence.is_finite() || !(0.0..=1.0).contains(&obs.confidence) {
            return Err(TempoFollowerSpecError::InvalidSample {
                reason: "观测置信度必须位于 [0.0, 1.0] 范围内",
            });
        }
        if !obs.onset_strength.is_finite() || obs.onset_strength < 0.0 {
            return Err(TempoFollowerSpecError::InvalidSample {
                reason: "瞬态起始强度必须为非负有限数",
            });
        }
        if obs.source_id.trim().is_empty() {
            return Err(TempoFollowerSpecError::InvalidSample {
                reason: "音频源标识不能为空",
            });
        }
        if let Some(prev) = self.last_timestamp_ms
            && obs.timestamp_ms < prev
        {
            return Err(TempoFollowerSpecError::InvalidStepDuration {
                timestamp_ms: obs.timestamp_ms,
                previous_ms: prev,
            });
        }

        self.last_timestamp_ms = Some(obs.timestamp_ms);
        self.last_confidence = obs.confidence;
        let band = classify_confidence(obs.confidence, &self.config);

        if self.mode == FollowerMode::ManualFallback {
            self.update_source_stats(&obs.source_id, obs.raw_bpm, obs.confidence, false, false);
            return Ok(self.build_decision(OctaveGuardAction::Accepted, band));
        }

        if obs.confidence < self.config.fallback_confidence_threshold {
            self.low_conf_streak += 1;
            self.recovery_streak = 0;
            self.lock_streak = 0;
            self.rejected_count += 1;
            self.update_source_stats(&obs.source_id, obs.raw_bpm, obs.confidence, false, false);
            self.enter_hold_fallback(obs.timestamp_ms, FallbackReason::LowConfidence, obs.raw_bpm);
            return Ok(self.build_decision(OctaveGuardAction::RejectedOutlier, band));
        }

        let reference_bpm = self.locked_bpm.unwrap_or(self.effective_bpm);
        let (guarded_bpm, octave_action) =
            evaluate_octave_guard(obs.raw_bpm, reference_bpm, &self.config);

        match octave_action {
            OctaveGuardAction::RejectedOutlier => {
                self.rejected_count += 1;
                self.lock_streak = 0;
                self.recovery_streak = 0;
                self.update_source_stats(&obs.source_id, obs.raw_bpm, obs.confidence, false, false);
                self.record_event(
                    obs.timestamp_ms,
                    TempoEventKind::SampleRejected,
                    obs.raw_bpm,
                    self.effective_bpm,
                    obs.confidence,
                    String::from("倍速半速防护拒绝离群节拍"),
                );
                if self.mode == FollowerMode::Locked
                    && obs.confidence < self.config.lock_release_confidence
                {
                    self.release_lock(obs.timestamp_ms, obs.raw_bpm);
                    self.enter_hold_fallback(
                        obs.timestamp_ms,
                        FallbackReason::OctaveJumpRejected,
                        obs.raw_bpm,
                    );
                }
                return Ok(self.build_decision(octave_action, band));
            }
            OctaveGuardAction::CorrectedHalf => {
                self.octave_corrected_count += 1;
                self.accepted_count += 1;
                self.update_source_stats(&obs.source_id, guarded_bpm, obs.confidence, true, true);
                self.record_event(
                    obs.timestamp_ms,
                    TempoEventKind::OctaveCorrected,
                    obs.raw_bpm,
                    guarded_bpm,
                    obs.confidence,
                    String::from("检测到倍速跳变，已自动半速纠偏"),
                );
            }
            OctaveGuardAction::CorrectedDouble => {
                self.octave_corrected_count += 1;
                self.accepted_count += 1;
                self.update_source_stats(&obs.source_id, guarded_bpm, obs.confidence, true, true);
                self.record_event(
                    obs.timestamp_ms,
                    TempoEventKind::OctaveCorrected,
                    obs.raw_bpm,
                    guarded_bpm,
                    obs.confidence,
                    String::from("检测到半速跳变，已自动倍速纠偏"),
                );
            }
            OctaveGuardAction::Accepted => {
                self.accepted_count += 1;
                self.update_source_stats(&obs.source_id, guarded_bpm, obs.confidence, true, false);
                self.record_event(
                    obs.timestamp_ms,
                    TempoEventKind::SampleAccepted,
                    obs.raw_bpm,
                    guarded_bpm,
                    obs.confidence,
                    String::from("节拍观测通过校验并纳入锁定窗"),
                );
            }
        }

        self.push_window_sample(guarded_bpm);
        let target_bpm =
            self.effective_bpm + (guarded_bpm - self.effective_bpm) * self.config.smoothing_alpha;
        let slewed_bpm = clamp_slew(
            self.effective_bpm,
            target_bpm,
            self.config.max_slew_bpm_per_beat,
        );
        self.effective_bpm = slewed_bpm.clamp(self.config.min_bpm, self.config.max_bpm);

        let summary = self.window_summary();
        let jitter_ratio = if summary.mean_bpm > 0.0 {
            summary.std_dev_bpm / summary.mean_bpm
        } else {
            0.0
        };

        if self.mode == FollowerMode::HoldLastGood {
            if obs.confidence >= self.config.recovery_confidence_threshold
                && jitter_ratio <= self.config.max_jitter_ratio
            {
                self.recovery_streak += 1;
                if self.recovery_streak >= self.config.recovery_consecutive {
                    self.mode = FollowerMode::Tracking;
                    self.active_fallback_reason = FallbackReason::None;
                    self.hold_started_ms = None;
                    self.low_conf_streak = 0;
                    self.recovery_streak = 0;
                    self.record_event(
                        obs.timestamp_ms,
                        TempoEventKind::FallbackRecovered,
                        obs.raw_bpm,
                        self.effective_bpm,
                        obs.confidence,
                        String::from("置信度恢复稳定，退出回退保持模式"),
                    );
                }
            } else {
                self.recovery_streak = 0;
            }
        }

        if self.mode != FollowerMode::HoldLastGood {
            if jitter_ratio > self.config.max_jitter_ratio && summary.sample_count >= 3 {
                self.lock_streak = 0;
                if self.mode == FollowerMode::Locked {
                    self.release_lock(obs.timestamp_ms, obs.raw_bpm);
                }
                self.enter_hold_fallback(
                    obs.timestamp_ms,
                    FallbackReason::ExcessiveJitter,
                    obs.raw_bpm,
                );
            } else if obs.confidence >= self.config.lock_acquire_confidence && summary.is_stable {
                self.lock_streak += 1;
                self.low_conf_streak = 0;
                if self.mode == FollowerMode::Tracking
                    && self.lock_streak >= self.config.lock_acquire_consecutive
                {
                    let lock_value = summary.median_bpm;
                    self.locked_bpm = Some(lock_value);
                    self.fallback_bpm = lock_value;
                    self.effective_bpm = lock_value;
                    self.mode = FollowerMode::Locked;
                    self.record_event(
                        obs.timestamp_ms,
                        TempoEventKind::LockAcquired,
                        obs.raw_bpm,
                        lock_value,
                        obs.confidence,
                        String::from("锁定窗收敛稳定，已进入速度锁定状态"),
                    );
                } else if self.mode == FollowerMode::Locked {
                    self.locked_bpm = Some(self.effective_bpm);
                    self.fallback_bpm = self.effective_bpm;
                }
            } else if self.mode == FollowerMode::Locked
                && obs.confidence < self.config.lock_release_confidence
            {
                self.release_lock(obs.timestamp_ms, obs.raw_bpm);
            }
        }

        Ok(self.build_decision(octave_action, band))
    }

    pub fn tick_silence(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<TempoStepDecision, TempoFollowerSpecError> {
        if let Some(prev) = self.last_timestamp_ms
            && timestamp_ms < prev
        {
            return Err(TempoFollowerSpecError::InvalidStepDuration {
                timestamp_ms,
                previous_ms: prev,
            });
        }
        let elapsed_since_last = self
            .last_timestamp_ms
            .map(|prev| timestamp_ms.saturating_sub(prev))
            .unwrap_or(0);
        if self.mode != FollowerMode::ManualFallback
            && elapsed_since_last >= self.config.fallback_hold_ms
        {
            self.last_confidence = 0.0;
            self.enter_hold_fallback(
                timestamp_ms,
                FallbackReason::SignalDropout,
                self.effective_bpm,
            );
        }
        let band = classify_confidence(self.last_confidence, &self.config);
        Ok(self.build_decision(OctaveGuardAction::Accepted, band))
    }

    pub fn reset(&mut self) {
        self.mode = FollowerMode::Tracking;
        self.effective_bpm = self.config.default_bpm;
        self.locked_bpm = None;
        self.fallback_bpm = self.config.default_bpm;
        self.last_confidence = 0.0;
        self.last_timestamp_ms = None;
        self.window.clear();
        self.lock_streak = 0;
        self.low_conf_streak = 0;
        self.recovery_streak = 0;
        self.hold_started_ms = None;
        self.active_fallback_reason = FallbackReason::None;
        self.accepted_count = 0;
        self.octave_corrected_count = 0;
        self.rejected_count = 0;
        self.fallback_entry_count = 0;
        self.source_stats.clear();
        self.record_event(
            0,
            TempoEventKind::Reset,
            self.config.default_bpm,
            self.config.default_bpm,
            0.0,
            String::from("节拍跟随器状态已重置为默认配置"),
        );
    }

    pub fn window_summary(&self) -> LockWindowSummary {
        let values: Vec<f64> = self.window.iter().copied().collect();
        let sample_count = values.len();
        if sample_count == 0 {
            return LockWindowSummary {
                sample_count: 0,
                capacity: self.config.lock_window_beats,
                mean_bpm: self.effective_bpm,
                median_bpm: self.effective_bpm,
                std_dev_bpm: 0.0,
                is_stable: false,
            };
        }
        let sum: f64 = values.iter().sum();
        let mean_bpm = sum / sample_count as f64;
        let median_bpm = compute_median_bpm(&values).unwrap_or(mean_bpm);
        let std_dev_bpm = compute_std_dev(&values, mean_bpm);
        let is_stable = sample_count >= self.config.lock_window_beats.min(4)
            && std_dev_bpm <= self.config.lock_tolerance_bpm;
        LockWindowSummary {
            sample_count,
            capacity: self.config.lock_window_beats,
            mean_bpm,
            median_bpm,
            std_dev_bpm,
            is_stable,
        }
    }

    pub fn snapshot(&self) -> TempoFollowerSnapshot {
        let summary = self.window_summary();
        let elapsed_hold_ms = match (self.hold_started_ms, self.last_timestamp_ms) {
            (Some(start), Some(now)) => now.saturating_sub(start),
            _ => 0,
        };
        TempoFollowerSnapshot {
            mode: self.mode,
            effective_bpm: self.effective_bpm,
            locked_bpm: self.locked_bpm,
            fallback_bpm: self.fallback_bpm,
            confidence: self.last_confidence,
            confidence_band: classify_confidence(self.last_confidence, &self.config),
            fallback_reason: self.active_fallback_reason,
            window_mean_bpm: summary.mean_bpm,
            window_std_bpm: summary.std_dev_bpm,
            accepted_count: self.accepted_count,
            octave_corrected_count: self.octave_corrected_count,
            rejected_count: self.rejected_count,
            fallback_entry_count: self.fallback_entry_count,
            fallback_state: FallbackPolicyState {
                active_reason: self.active_fallback_reason,
                hold_started_ms: self.hold_started_ms,
                elapsed_hold_ms,
                low_conf_streak: self.low_conf_streak,
                recovery_streak: self.recovery_streak,
            },
            source_stats: self.source_stats.clone(),
        }
    }

    pub fn audit_events(&self) -> &[TempoAuditEvent] {
        &self.audit_events
    }

    pub fn active_sources(&self) -> BTreeSet<String> {
        self.source_stats.keys().cloned().collect()
    }

    fn push_window_sample(&mut self, bpm: f64) {
        if self.window.len() >= self.config.lock_window_beats {
            self.window.pop_front();
        }
        self.window.push_back(bpm);
    }

    fn release_lock(&mut self, timestamp_ms: u64, raw_bpm: f64) {
        self.locked_bpm = None;
        self.mode = FollowerMode::Tracking;
        self.lock_streak = 0;
        self.record_event(
            timestamp_ms,
            TempoEventKind::LockReleased,
            raw_bpm,
            self.effective_bpm,
            self.last_confidence,
            String::from("置信度低于释放阈值，已解除速度锁定"),
        );
    }

    fn enter_hold_fallback(&mut self, timestamp_ms: u64, reason: FallbackReason, raw_bpm: f64) {
        if self.mode != FollowerMode::HoldLastGood {
            self.mode = FollowerMode::HoldLastGood;
            self.active_fallback_reason = reason;
            self.hold_started_ms = Some(timestamp_ms);
            self.locked_bpm = None;
            self.effective_bpm = self.fallback_bpm;
            self.fallback_entry_count += 1;
            self.record_event(
                timestamp_ms,
                TempoEventKind::FallbackEntered,
                raw_bpm,
                self.fallback_bpm,
                self.last_confidence,
                String::from("触发置信度回退，保持最后稳定速度"),
            );
        } else {
            self.active_fallback_reason = reason;
            self.effective_bpm = self.fallback_bpm;
        }
    }

    fn update_source_stats(
        &mut self,
        source_id: &str,
        bpm: f64,
        confidence: f64,
        accepted: bool,
        corrected: bool,
    ) {
        let entry = self
            .source_stats
            .entry(source_id.to_string())
            .or_insert(SourceTrackStats {
                observed_count: 0,
                accepted_count: 0,
                octave_corrected_count: 0,
                last_bpm: bpm,
                last_confidence: confidence,
            });
        entry.observed_count += 1;
        if accepted {
            entry.accepted_count += 1;
        }
        if corrected {
            entry.octave_corrected_count += 1;
        }
        entry.last_bpm = bpm;
        entry.last_confidence = confidence;
    }

    fn record_event(
        &mut self,
        timestamp_ms: u64,
        kind: TempoEventKind,
        raw_bpm: f64,
        applied_bpm: f64,
        confidence: f64,
        detail: String,
    ) {
        if self.audit_events.len() >= self.config.max_audit_events {
            self.audit_events.remove(0);
        }
        let seq = self.next_event_seq;
        self.next_event_seq += 1;
        self.audit_events.push(TempoAuditEvent {
            seq,
            timestamp_ms,
            kind,
            raw_bpm,
            applied_bpm,
            confidence,
            mode: self.mode,
            detail,
        });
    }

    fn build_decision(
        &self,
        octave_action: OctaveGuardAction,
        confidence_band: BeatConfidenceBand,
    ) -> TempoStepDecision {
        let summary = self.window_summary();
        let fill_ratio = summary.sample_count as f64 / self.config.lock_window_beats as f64;
        let normalized_std = if self.config.lock_tolerance_bpm > 0.0 {
            (summary.std_dev_bpm / self.config.lock_tolerance_bpm).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let stability_score = if summary.sample_count == 0 {
            0.0
        } else {
            (1.0 - normalized_std * 0.7) * fill_ratio.clamp(0.0, 1.0)
        };
        TempoStepDecision {
            output_bpm: self.effective_bpm,
            mode: self.mode,
            octave_action,
            fallback_reason: self.active_fallback_reason,
            confidence_band,
            window_fill_ratio: fill_ratio.clamp(0.0, 1.0),
            stability_score: stability_score.clamp(0.0, 1.0),
        }
    }
}

#[cfg(test)]
mod tests;
