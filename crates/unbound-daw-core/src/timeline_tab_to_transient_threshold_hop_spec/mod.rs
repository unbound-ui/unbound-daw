use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_PEAK_THRESHOLD_DB: f64 = -72.0;
const MAX_PEAK_THRESHOLD_DB: f64 = 0.0;
const MAX_RISE_DB: f64 = 48.0;
const MAX_DEBOUNCE_MS: f64 = 2000.0;
const DEFAULT_MIN_STEP_SAMPLES: u64 = 64;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HopDirection {
    Forward,
    Backward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SensitivityPreset {
    UltraSensitive,
    Balanced,
    StrongPeaksOnly,
    Custom,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientCandidate {
    pub sample_pos: u64,
    pub peak_db: f64,
    pub rise_db: f64,
    pub track_id: u32,
    pub clip_id: u64,
}

impl TransientCandidate {
    pub fn new(
        track_id: u32,
        clip_id: u64,
        sample_pos: u64,
        peak_db: f64,
        rise_db: f64,
    ) -> Result<Self, TransientSpecError> {
        if !peak_db.is_finite() {
            return Err(TransientSpecError::NonFiniteMetric { field: "peak_db" });
        }
        if !rise_db.is_finite() {
            return Err(TransientSpecError::NonFiniteMetric { field: "rise_db" });
        }
        if peak_db > 6.0 || peak_db < -144.0 {
            return Err(TransientSpecError::InvalidPeakDb { peak_db });
        }
        if rise_db < 0.0 || rise_db > 96.0 {
            return Err(TransientSpecError::InvalidRiseDb { rise_db });
        }
        Ok(Self {
            sample_pos,
            peak_db,
            rise_db,
            track_id,
            clip_id,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TransientSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    ThresholdOutOfBounds {
        value_db: f64,
        min_db: f64,
        max_db: f64,
    },
    InvalidRiseThreshold {
        rise_db: f64,
    },
    InvalidDebounceWindow {
        window_ms: f64,
        max_ms: f64,
    },
    InvalidMinStepSamples {
        min_step_samples: u64,
    },
    NonFiniteMetric {
        field: &'static str,
    },
    InvalidClipRange {
        start_sample: u64,
        end_sample: u64,
    },
    InvalidPeakDb {
        peak_db: f64,
    },
    InvalidRiseDb {
        rise_db: f64,
    },
    DuplicateCandidatePosition {
        sample_pos: u64,
        track_id: u32,
    },
    UnknownTrack {
        track_id: u32,
    },
    TrackLocked {
        track_id: u32,
    },
}

impl fmt::Display for TransientSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::ThresholdOutOfBounds {
                value_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "瞬态峰值阈值超出范围：{value_db:.2} dB，允许范围为 {min_db:.2}..={max_db:.2} dB"
                )
            }
            Self::InvalidRiseThreshold { rise_db } => {
                write!(
                    f,
                    "瞬态上升斜率阈值无效：{rise_db:.2} dB，允许范围为 0.00..={MAX_RISE_DB:.2} dB"
                )
            }
            Self::InvalidDebounceWindow { window_ms, max_ms } => {
                write!(
                    f,
                    "防抖窗口无效：{window_ms:.2} ms，允许范围为 0.00..={max_ms:.2} ms"
                )
            }
            Self::InvalidMinStepSamples { min_step_samples } => {
                write!(f, "最小步进采样点无效：{min_step_samples}，必须大于 0")
            }
            Self::NonFiniteMetric { field } => {
                write!(f, "指标字段包含非有限数值：{field}")
            }
            Self::InvalidClipRange {
                start_sample,
                end_sample,
            } => {
                write!(
                    f,
                    "片段范围无效：起点 {start_sample} 必须严格小于终点 {end_sample}"
                )
            }
            Self::InvalidPeakDb { peak_db } => {
                write!(f, "瞬态峰值电平超出有效范围：{peak_db:.2} dB")
            }
            Self::InvalidRiseDb { rise_db } => {
                write!(f, "瞬态上升幅值超出有效范围：{rise_db:.2} dB")
            }
            Self::DuplicateCandidatePosition {
                sample_pos,
                track_id,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 在采样点 {sample_pos} 已存在重复瞬态候选"
                )
            }
            Self::UnknownTrack { track_id } => {
                write!(f, "未找到指定轨道：{track_id}")
            }
            Self::TrackLocked { track_id } => {
                write!(f, "轨道 {track_id} 已锁定，禁止执行瞬态跳转")
            }
        }
    }
}

impl std::error::Error for TransientSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ThresholdPolicy {
    pub preset: SensitivityPreset,
    pub peak_threshold_db: f64,
    pub min_rise_db: f64,
    pub min_debounce_ms: f64,
    pub min_step_samples: u64,
    pub wrap_around: bool,
    pub include_clip_edges: bool,
}

impl ThresholdPolicy {
    pub fn from_preset(preset: SensitivityPreset) -> Self {
        match preset {
            SensitivityPreset::UltraSensitive => Self {
                preset,
                peak_threshold_db: -36.0,
                min_rise_db: 2.5,
                min_debounce_ms: 8.0,
                min_step_samples: 32,
                wrap_around: true,
                include_clip_edges: true,
            },
            SensitivityPreset::Balanced => Self {
                preset,
                peak_threshold_db: -18.0,
                min_rise_db: 6.0,
                min_debounce_ms: 15.0,
                min_step_samples: DEFAULT_MIN_STEP_SAMPLES,
                wrap_around: false,
                include_clip_edges: false,
            },
            SensitivityPreset::StrongPeaksOnly => Self {
                preset,
                peak_threshold_db: -9.0,
                min_rise_db: 12.0,
                min_debounce_ms: 35.0,
                min_step_samples: 128,
                wrap_around: false,
                include_clip_edges: false,
            },
            SensitivityPreset::Custom => Self {
                preset,
                peak_threshold_db: -18.0,
                min_rise_db: 6.0,
                min_debounce_ms: 15.0,
                min_step_samples: DEFAULT_MIN_STEP_SAMPLES,
                wrap_around: false,
                include_clip_edges: false,
            },
        }
    }

    pub fn balanced() -> Self {
        Self::from_preset(SensitivityPreset::Balanced)
    }

    pub fn with_peak_threshold_db(mut self, value_db: f64) -> Self {
        self.peak_threshold_db = value_db;
        self.preset = SensitivityPreset::Custom;
        self
    }

    pub fn with_min_rise_db(mut self, rise_db: f64) -> Self {
        self.min_rise_db = rise_db;
        self.preset = SensitivityPreset::Custom;
        self
    }

    pub fn with_min_debounce_ms(mut self, window_ms: f64) -> Self {
        self.min_debounce_ms = window_ms;
        self.preset = SensitivityPreset::Custom;
        self
    }

    pub fn with_min_step_samples(mut self, min_step_samples: u64) -> Self {
        self.min_step_samples = min_step_samples;
        self.preset = SensitivityPreset::Custom;
        self
    }

    pub fn with_wrap_around(mut self, wrap_around: bool) -> Self {
        self.wrap_around = wrap_around;
        self
    }

    pub fn with_include_clip_edges(mut self, include_clip_edges: bool) -> Self {
        self.include_clip_edges = include_clip_edges;
        self
    }

    pub fn validate(&self) -> Result<(), TransientSpecError> {
        if !self.peak_threshold_db.is_finite() {
            return Err(TransientSpecError::NonFiniteMetric {
                field: "peak_threshold_db",
            });
        }
        if !self.min_rise_db.is_finite() {
            return Err(TransientSpecError::NonFiniteMetric {
                field: "min_rise_db",
            });
        }
        if !self.min_debounce_ms.is_finite() {
            return Err(TransientSpecError::NonFiniteMetric {
                field: "min_debounce_ms",
            });
        }
        if self.peak_threshold_db < MIN_PEAK_THRESHOLD_DB
            || self.peak_threshold_db > MAX_PEAK_THRESHOLD_DB
        {
            return Err(TransientSpecError::ThresholdOutOfBounds {
                value_db: self.peak_threshold_db,
                min_db: MIN_PEAK_THRESHOLD_DB,
                max_db: MAX_PEAK_THRESHOLD_DB,
            });
        }
        if self.min_rise_db < 0.0 || self.min_rise_db > MAX_RISE_DB {
            return Err(TransientSpecError::InvalidRiseThreshold {
                rise_db: self.min_rise_db,
            });
        }
        if self.min_debounce_ms < 0.0 || self.min_debounce_ms > MAX_DEBOUNCE_MS {
            return Err(TransientSpecError::InvalidDebounceWindow {
                window_ms: self.min_debounce_ms,
                max_ms: MAX_DEBOUNCE_MS,
            });
        }
        if self.min_step_samples == 0 {
            return Err(TransientSpecError::InvalidMinStepSamples {
                min_step_samples: self.min_step_samples,
            });
        }
        Ok(())
    }

    pub fn effective_debounce_samples(
        &self,
        sample_rate_hz: u32,
    ) -> Result<u64, TransientSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        self.validate()?;
        let window_samples = ((self.min_debounce_ms * f64::from(sample_rate_hz)) / 1000.0)
            .ceil()
            .max(0.0) as u64;
        Ok(window_samples.max(self.min_step_samples))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientFilterResult {
    pub accepted: Vec<TransientCandidate>,
    pub rejected_below_peak: usize,
    pub rejected_low_rise: usize,
    pub rejected_debounced: usize,
    pub rejected_out_of_range: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HopOutcome {
    Jumped {
        from_sample: u64,
        to_sample: u64,
        direction: HopDirection,
        wrapped: bool,
        candidate_index: usize,
    },
    BlockedAtEdge {
        current_sample: u64,
        direction: HopDirection,
    },
    NoEligibleTransients {
        current_sample: u64,
        direction: HopDirection,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransientHopAuditEntry {
    pub sequence: u64,
    pub track_id: u32,
    pub from_sample: u64,
    pub to_sample: Option<u64>,
    pub direction: HopDirection,
    pub wrapped: bool,
    pub debounce_samples: u64,
}

#[derive(Debug, Clone)]
pub struct TransientHopPlanner {
    sample_rate_hz: u32,
    policy: ThresholdPolicy,
    clip_bounds: BTreeMap<u32, (u64, u64)>,
    candidates_by_track: BTreeMap<u32, BTreeMap<u64, TransientCandidate>>,
    locked_tracks: BTreeSet<u32>,
    audit_log: Vec<TransientHopAuditEntry>,
    next_sequence: u64,
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), TransientSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(TransientSpecError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

impl TransientHopPlanner {
    pub fn new(sample_rate_hz: u32, policy: ThresholdPolicy) -> Result<Self, TransientSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        policy.validate()?;
        Ok(Self {
            sample_rate_hz,
            policy,
            clip_bounds: BTreeMap::new(),
            candidates_by_track: BTreeMap::new(),
            locked_tracks: BTreeSet::new(),
            audit_log: Vec::new(),
            next_sequence: 1,
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn policy(&self) -> &ThresholdPolicy {
        &self.policy
    }

    pub fn set_policy(&mut self, policy: ThresholdPolicy) -> Result<(), TransientSpecError> {
        policy.validate()?;
        self.policy = policy;
        Ok(())
    }

    pub fn set_clip_bounds(
        &mut self,
        track_id: u32,
        start_sample: u64,
        end_sample: u64,
    ) -> Result<(), TransientSpecError> {
        if start_sample >= end_sample {
            return Err(TransientSpecError::InvalidClipRange {
                start_sample,
                end_sample,
            });
        }
        self.clip_bounds
            .insert(track_id, (start_sample, end_sample));
        self.candidates_by_track.entry(track_id).or_default();
        Ok(())
    }

    pub fn clear_clip_bounds(&mut self, track_id: u32) {
        self.clip_bounds.remove(&track_id);
    }

    pub fn insert_candidate(
        &mut self,
        candidate: TransientCandidate,
    ) -> Result<(), TransientSpecError> {
        if !candidate.peak_db.is_finite() {
            return Err(TransientSpecError::NonFiniteMetric { field: "peak_db" });
        }
        if !candidate.rise_db.is_finite() {
            return Err(TransientSpecError::NonFiniteMetric { field: "rise_db" });
        }
        let track_map = self
            .candidates_by_track
            .entry(candidate.track_id)
            .or_default();
        if track_map.contains_key(&candidate.sample_pos) {
            return Err(TransientSpecError::DuplicateCandidatePosition {
                sample_pos: candidate.sample_pos,
                track_id: candidate.track_id,
            });
        }
        track_map.insert(candidate.sample_pos, candidate);
        Ok(())
    }

    pub fn remove_candidate(
        &mut self,
        track_id: u32,
        sample_pos: u64,
    ) -> Option<TransientCandidate> {
        self.candidates_by_track
            .get_mut(&track_id)
            .and_then(|track_map| track_map.remove(&sample_pos))
    }

    pub fn set_track_locked(&mut self, track_id: u32, locked: bool) {
        if locked {
            self.locked_tracks.insert(track_id);
        } else {
            self.locked_tracks.remove(&track_id);
        }
    }

    pub fn is_track_locked(&self, track_id: u32) -> bool {
        self.locked_tracks.contains(&track_id)
    }

    pub fn filter_track_transients(
        &self,
        track_id: u32,
    ) -> Result<TransientFilterResult, TransientSpecError> {
        let track_map = self
            .candidates_by_track
            .get(&track_id)
            .ok_or(TransientSpecError::UnknownTrack { track_id })?;
        let debounce_samples = self
            .policy
            .effective_debounce_samples(self.sample_rate_hz)?;
        let clip_range = self.clip_bounds.get(&track_id).copied();

        let mut accepted: Vec<TransientCandidate> = Vec::new();
        let mut rejected_below_peak = 0usize;
        let mut rejected_low_rise = 0usize;
        let mut rejected_debounced = 0usize;
        let mut rejected_out_of_range = 0usize;

        for candidate in track_map.values() {
            if let Some((start, end)) = clip_range
                && (candidate.sample_pos < start || candidate.sample_pos > end)
            {
                rejected_out_of_range += 1;
                continue;
            }
            if candidate.peak_db < self.policy.peak_threshold_db {
                rejected_below_peak += 1;
                continue;
            }
            if candidate.rise_db < self.policy.min_rise_db {
                rejected_low_rise += 1;
                continue;
            }
            if let Some(last) = accepted.last_mut()
                && candidate.sample_pos.saturating_sub(last.sample_pos) < debounce_samples
            {
                if candidate.peak_db > last.peak_db {
                    *last = candidate.clone();
                }
                rejected_debounced += 1;
                continue;
            }
            accepted.push(candidate.clone());
        }

        Ok(TransientFilterResult {
            accepted,
            rejected_below_peak,
            rejected_low_rise,
            rejected_debounced,
            rejected_out_of_range,
        })
    }

    fn effective_hop_positions(&self, track_id: u32) -> Result<Vec<u64>, TransientSpecError> {
        let filtered = self.filter_track_transients(track_id)?;
        let mut positions: BTreeSet<u64> = filtered
            .accepted
            .iter()
            .map(|candidate| candidate.sample_pos)
            .collect();
        if self.policy.include_clip_edges
            && let Some((start, end)) = self.clip_bounds.get(&track_id).copied()
        {
            positions.insert(start);
            positions.insert(end);
        }
        Ok(positions.into_iter().collect())
    }

    pub fn preview_hop(
        &self,
        track_id: u32,
        current_sample: u64,
        direction: HopDirection,
    ) -> Result<HopOutcome, TransientSpecError> {
        if self.is_track_locked(track_id) {
            return Err(TransientSpecError::TrackLocked { track_id });
        }
        let positions = self.effective_hop_positions(track_id)?;
        if positions.is_empty() {
            return Ok(HopOutcome::NoEligibleTransients {
                current_sample,
                direction,
            });
        }

        match direction {
            HopDirection::Forward => {
                if let Some((idx, &to_sample)) = positions
                    .iter()
                    .enumerate()
                    .find(|&(_, &pos)| pos > current_sample)
                {
                    return Ok(HopOutcome::Jumped {
                        from_sample: current_sample,
                        to_sample,
                        direction,
                        wrapped: false,
                        candidate_index: idx,
                    });
                }
                if self.policy.wrap_around
                    && let Some(&first) = positions.first()
                {
                    return Ok(HopOutcome::Jumped {
                        from_sample: current_sample,
                        to_sample: first,
                        direction,
                        wrapped: true,
                        candidate_index: 0,
                    });
                }
                Ok(HopOutcome::BlockedAtEdge {
                    current_sample,
                    direction,
                })
            }
            HopDirection::Backward => {
                if let Some((idx, &to_sample)) = positions
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|&(_, &pos)| pos < current_sample)
                {
                    return Ok(HopOutcome::Jumped {
                        from_sample: current_sample,
                        to_sample,
                        direction,
                        wrapped: false,
                        candidate_index: idx,
                    });
                }
                if self.policy.wrap_around
                    && let Some(&last) = positions.last()
                {
                    let last_idx = positions.len().saturating_sub(1);
                    return Ok(HopOutcome::Jumped {
                        from_sample: current_sample,
                        to_sample: last,
                        direction,
                        wrapped: true,
                        candidate_index: last_idx,
                    });
                }
                Ok(HopOutcome::BlockedAtEdge {
                    current_sample,
                    direction,
                })
            }
        }
    }

    pub fn hop(
        &mut self,
        track_id: u32,
        current_sample: u64,
        direction: HopDirection,
    ) -> Result<HopOutcome, TransientSpecError> {
        let outcome = self.preview_hop(track_id, current_sample, direction)?;
        let debounce_samples = self
            .policy
            .effective_debounce_samples(self.sample_rate_hz)?;
        let (to_sample, wrapped) = match outcome {
            HopOutcome::Jumped {
                to_sample, wrapped, ..
            } => (Some(to_sample), wrapped),
            HopOutcome::BlockedAtEdge { .. } | HopOutcome::NoEligibleTransients { .. } => {
                (None, false)
            }
        };
        let entry = TransientHopAuditEntry {
            sequence: self.next_sequence,
            track_id,
            from_sample: current_sample,
            to_sample,
            direction,
            wrapped,
            debounce_samples,
        };
        self.next_sequence += 1;
        self.audit_log.push(entry);
        Ok(outcome)
    }

    pub fn hop_multi_step(
        &mut self,
        track_id: u32,
        current_sample: u64,
        direction: HopDirection,
        steps: usize,
    ) -> Result<Vec<HopOutcome>, TransientSpecError> {
        let mut cursor = current_sample;
        let mut outcomes = Vec::with_capacity(steps);
        for _ in 0..steps {
            let outcome = self.hop(track_id, cursor, direction)?;
            outcomes.push(outcome);
            match outcome {
                HopOutcome::Jumped { to_sample, .. } => {
                    cursor = to_sample;
                }
                HopOutcome::BlockedAtEdge { .. } | HopOutcome::NoEligibleTransients { .. } => {
                    break;
                }
            }
        }
        Ok(outcomes)
    }

    pub fn track_summary(&self) -> BTreeMap<u32, usize> {
        let mut summary = BTreeMap::new();
        for (&track_id, map) in &self.candidates_by_track {
            summary.insert(track_id, map.len());
        }
        summary
    }

    pub fn audit_log(&self) -> &[TransientHopAuditEntry] {
        &self.audit_log
    }

    pub fn clear_audit_log(&mut self) {
        self.audit_log.clear();
    }
}

#[cfg(test)]
mod tests;
