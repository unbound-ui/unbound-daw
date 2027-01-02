use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SliceGridSnapPolicy {
    pub sample_rate_hz: u32,
    pub min_spacing_samples: u64,
    pub sensitivity_threshold_milli: u16,
    pub max_zero_cross_offset_samples: u64,
    pub grid_quantum_samples: u64,
    pub max_grid_snap_offset_samples: u64,
    pub max_slice_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransientCandidate {
    pub candidate_id: u64,
    pub detected_sample: u64,
    pub zero_cross_sample: u64,
    pub strength_milli: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RejectedSliceReason {
    BelowSensitivityThreshold,
    DebouncedMinSpacing,
    ZeroCrossOffsetExceeded,
    GridSnapOffsetExceeded,
    ExceedsMaxSliceCount,
}

impl fmt::Display for RejectedSliceReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BelowSensitivityThreshold => f.write_str("低于灵敏度阈值"),
            Self::DebouncedMinSpacing => f.write_str("小于最小间距已去抖"),
            Self::ZeroCrossOffsetExceeded => f.write_str("零交叉点吸附偏移超限"),
            Self::GridSnapOffsetExceeded => f.write_str("网格吸附偏移超限"),
            Self::ExceedsMaxSliceCount => f.write_str("超出最大切片数量上限"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcceptedSlice {
    pub candidate_id: u64,
    pub detected_sample: u64,
    pub zero_cross_sample: u64,
    pub snapped_sample: u64,
    pub zero_cross_offset_samples: i64,
    pub grid_snap_offset_samples: i64,
    pub strength_milli: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RejectedSlice {
    pub candidate_id: u64,
    pub detected_sample: u64,
    pub reason: RejectedSliceReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SliceGridSnapError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    ZeroMinSpacing,
    SensitivityOutOfRange {
        value: u16,
    },
    ZeroCrossOffsetTooLarge {
        value: u64,
        limit: u64,
    },
    GridSnapWithoutQuantum,
    ZeroMaxSliceCount,
    DuplicateCandidateId {
        candidate_id: u64,
    },
    CandidateStrengthOutOfRange {
        candidate_id: u64,
        strength_milli: u16,
    },
    ZeroCrossOffsetOverflow {
        candidate_id: u64,
    },
    GridSnapOffsetOverflow {
        candidate_id: u64,
    },
    NonMonotonicSlices {
        prev_sample: u64,
        next_sample: u64,
    },
    SpacingInvariantViolated {
        prev_id: u64,
        next_id: u64,
        gap_samples: u64,
        min_spacing: u64,
    },
    ThresholdInvariantViolated {
        candidate_id: u64,
        strength_milli: u16,
        threshold_milli: u16,
    },
    ZeroCrossInvariantViolated {
        candidate_id: u64,
        offset_abs: u64,
        max_offset: u64,
    },
    GridSnapInvariantViolated {
        candidate_id: u64,
        offset_abs: u64,
        max_offset: u64,
    },
}

impl fmt::Display for SliceGridSnapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率非法：{sample_rate_hz} Hz")
            }
            Self::ZeroMinSpacing => f.write_str("最小切片间距必须大于 0 采样点"),
            Self::SensitivityOutOfRange { value } => {
                write!(f, "灵敏度阈值超出范围：{value}，允许范围为 0..=1000")
            }
            Self::ZeroCrossOffsetTooLarge { value, limit } => {
                write!(f, "零交叉点最大允许偏移超限：{value} > {limit}")
            }
            Self::GridSnapWithoutQuantum => {
                f.write_str("未配置网格步长时不允许启用网格吸附偏移上限")
            }
            Self::ZeroMaxSliceCount => f.write_str("最大切片数量上限必须大于 0"),
            Self::DuplicateCandidateId { candidate_id } => {
                write!(f, "候选瞬态标识重复：{candidate_id}")
            }
            Self::CandidateStrengthOutOfRange {
                candidate_id,
                strength_milli,
            } => {
                write!(
                    f,
                    "候选瞬态 {candidate_id} 强度超限：{strength_milli}，允许范围为 0..=1000"
                )
            }
            Self::ZeroCrossOffsetOverflow { candidate_id } => {
                write!(
                    f,
                    "候选瞬态 {candidate_id} 的零交叉点偏移超出有符号整数范围"
                )
            }
            Self::GridSnapOffsetOverflow { candidate_id } => {
                write!(
                    f,
                    "候选瞬态 {candidate_id} 的网格吸附偏移超出有符号整数范围"
                )
            }
            Self::NonMonotonicSlices {
                prev_sample,
                next_sample,
            } => {
                write!(
                    f,
                    "已接纳切片未保持单调非降序：{prev_sample} -> {next_sample}"
                )
            }
            Self::SpacingInvariantViolated {
                prev_id,
                next_id,
                gap_samples,
                min_spacing,
            } => {
                write!(
                    f,
                    "切片间距不变量被破坏：{prev_id} 与 {next_id} 间距为 {gap_samples}，低于最小间距 {min_spacing}"
                )
            }
            Self::ThresholdInvariantViolated {
                candidate_id,
                strength_milli,
                threshold_milli,
            } => {
                write!(
                    f,
                    "切片灵敏度不变量被破坏：{candidate_id} 强度 {strength_milli} 低于阈值 {threshold_milli}"
                )
            }
            Self::ZeroCrossInvariantViolated {
                candidate_id,
                offset_abs,
                max_offset,
            } => {
                write!(
                    f,
                    "切片零交叉点偏移不变量被破坏：{candidate_id} 偏移 {offset_abs} 超过上限 {max_offset}"
                )
            }
            Self::GridSnapInvariantViolated {
                candidate_id,
                offset_abs,
                max_offset,
            } => {
                write!(
                    f,
                    "切片网格吸附偏移不变量被破坏：{candidate_id} 偏移 {offset_abs} 超过上限 {max_offset}"
                )
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SliceGridSnapReport {
    pub accepted: Vec<AcceptedSlice>,
    pub rejected: Vec<RejectedSlice>,
    pub reason_counts: BTreeMap<RejectedSliceReason, usize>,
    pub accepted_ids: BTreeSet<u64>,
    pub max_abs_zero_cross_offset: u64,
    pub max_abs_grid_snap_offset: u64,
}

impl SliceGridSnapReport {
    pub fn accepted_count(&self) -> usize {
        self.accepted.len()
    }

    pub fn rejected_count(&self) -> usize {
        self.rejected.len()
    }

    pub fn has_accepted(&self, candidate_id: u64) -> bool {
        self.accepted_ids.contains(&candidate_id)
    }
}

pub fn default_slice_grid_snap_policy() -> SliceGridSnapPolicy {
    SliceGridSnapPolicy {
        sample_rate_hz: 48_000,
        min_spacing_samples: 2_400,
        sensitivity_threshold_milli: 250,
        max_zero_cross_offset_samples: 256,
        grid_quantum_samples: 12_000,
        max_grid_snap_offset_samples: 1_200,
        max_slice_count: 1_024,
    }
}

pub fn validate_policy(policy: &SliceGridSnapPolicy) -> Result<(), SliceGridSnapError> {
    if !(8_000..=384_000).contains(&policy.sample_rate_hz) {
        return Err(SliceGridSnapError::InvalidSampleRate {
            sample_rate_hz: policy.sample_rate_hz,
        });
    }
    if policy.min_spacing_samples == 0 {
        return Err(SliceGridSnapError::ZeroMinSpacing);
    }
    if policy.sensitivity_threshold_milli > 1_000 {
        return Err(SliceGridSnapError::SensitivityOutOfRange {
            value: policy.sensitivity_threshold_milli,
        });
    }
    let zero_cross_limit = u64::from(policy.sample_rate_hz) / 10;
    if policy.max_zero_cross_offset_samples > zero_cross_limit {
        return Err(SliceGridSnapError::ZeroCrossOffsetTooLarge {
            value: policy.max_zero_cross_offset_samples,
            limit: zero_cross_limit,
        });
    }
    if policy.grid_quantum_samples == 0 && policy.max_grid_snap_offset_samples > 0 {
        return Err(SliceGridSnapError::GridSnapWithoutQuantum);
    }
    if policy.max_slice_count == 0 {
        return Err(SliceGridSnapError::ZeroMaxSliceCount);
    }
    Ok(())
}

pub fn compute_signed_offset(origin: u64, target: u64) -> Option<i64> {
    if target >= origin {
        i64::try_from(target - origin).ok()
    } else {
        let magnitude = i64::try_from(origin - target).ok()?;
        magnitude.checked_neg()
    }
}

pub fn compute_nearest_grid_sample(sample: u64, quantum: u64) -> u64 {
    if quantum == 0 {
        return sample;
    }
    let remainder = sample % quantum;
    let lower = sample - remainder;
    let half = quantum / 2;
    let round_up = if quantum % 2 == 0 {
        remainder >= half
    } else {
        remainder > half
    };
    if round_up {
        lower.saturating_add(quantum)
    } else {
        lower
    }
}

pub fn validate_and_snap_transients(
    policy: &SliceGridSnapPolicy,
    candidates: &[TransientCandidate],
) -> Result<SliceGridSnapReport, SliceGridSnapError> {
    validate_policy(policy)?;

    let mut seen_ids = BTreeSet::new();
    let mut ordered = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        if !seen_ids.insert(candidate.candidate_id) {
            return Err(SliceGridSnapError::DuplicateCandidateId {
                candidate_id: candidate.candidate_id,
            });
        }
        if candidate.strength_milli > 1_000 {
            return Err(SliceGridSnapError::CandidateStrengthOutOfRange {
                candidate_id: candidate.candidate_id,
                strength_milli: candidate.strength_milli,
            });
        }
        ordered.push(candidate);
    }

    ordered.sort_by_key(|item| (item.detected_sample, item.candidate_id));

    let mut accepted: Vec<AcceptedSlice> = Vec::new();
    let mut rejected: Vec<RejectedSlice> = Vec::new();
    let mut reason_counts: BTreeMap<RejectedSliceReason, usize> = BTreeMap::new();
    let mut accepted_ids: BTreeSet<u64> = BTreeSet::new();
    let mut max_abs_zero_cross_offset: u64 = 0;
    let mut max_abs_grid_snap_offset: u64 = 0;

    let mut record_rejection = |candidate: &TransientCandidate, reason: RejectedSliceReason| {
        rejected.push(RejectedSlice {
            candidate_id: candidate.candidate_id,
            detected_sample: candidate.detected_sample,
            reason,
        });
        let count = reason_counts.entry(reason).or_insert(0);
        *count += 1;
    };

    for candidate in ordered {
        if candidate.strength_milli < policy.sensitivity_threshold_milli {
            record_rejection(candidate, RejectedSliceReason::BelowSensitivityThreshold);
            continue;
        }

        let zero_cross_abs = candidate
            .zero_cross_sample
            .abs_diff(candidate.detected_sample);
        if zero_cross_abs > policy.max_zero_cross_offset_samples {
            record_rejection(candidate, RejectedSliceReason::ZeroCrossOffsetExceeded);
            continue;
        }

        let zero_cross_offset_samples =
            compute_signed_offset(candidate.detected_sample, candidate.zero_cross_sample).ok_or(
                SliceGridSnapError::ZeroCrossOffsetOverflow {
                    candidate_id: candidate.candidate_id,
                },
            )?;

        let snapped_sample = if policy.grid_quantum_samples > 0 {
            compute_nearest_grid_sample(candidate.zero_cross_sample, policy.grid_quantum_samples)
        } else {
            candidate.zero_cross_sample
        };

        let grid_snap_abs = snapped_sample.abs_diff(candidate.zero_cross_sample);
        if policy.grid_quantum_samples > 0 && grid_snap_abs > policy.max_grid_snap_offset_samples {
            record_rejection(candidate, RejectedSliceReason::GridSnapOffsetExceeded);
            continue;
        }

        let grid_snap_offset_samples =
            compute_signed_offset(candidate.zero_cross_sample, snapped_sample).ok_or(
                SliceGridSnapError::GridSnapOffsetOverflow {
                    candidate_id: candidate.candidate_id,
                },
            )?;

        if let Some(prev) = accepted.last() {
            if snapped_sample.saturating_sub(prev.snapped_sample) < policy.min_spacing_samples {
                record_rejection(candidate, RejectedSliceReason::DebouncedMinSpacing);
                continue;
            }
        }

        if accepted.len() >= policy.max_slice_count {
            record_rejection(candidate, RejectedSliceReason::ExceedsMaxSliceCount);
            continue;
        }

        if zero_cross_abs > max_abs_zero_cross_offset {
            max_abs_zero_cross_offset = zero_cross_abs;
        }
        if grid_snap_abs > max_abs_grid_snap_offset {
            max_abs_grid_snap_offset = grid_snap_abs;
        }

        accepted_ids.insert(candidate.candidate_id);
        accepted.push(AcceptedSlice {
            candidate_id: candidate.candidate_id,
            detected_sample: candidate.detected_sample,
            zero_cross_sample: candidate.zero_cross_sample,
            snapped_sample,
            zero_cross_offset_samples,
            grid_snap_offset_samples,
            strength_milli: candidate.strength_milli,
        });
    }

    verify_slice_spacing_invariants(policy, &accepted)?;

    Ok(SliceGridSnapReport {
        accepted,
        rejected,
        reason_counts,
        accepted_ids,
        max_abs_zero_cross_offset,
        max_abs_grid_snap_offset,
    })
}

pub fn verify_slice_spacing_invariants(
    policy: &SliceGridSnapPolicy,
    slices: &[AcceptedSlice],
) -> Result<(), SliceGridSnapError> {
    validate_policy(policy)?;

    for slice in slices {
        if slice.strength_milli < policy.sensitivity_threshold_milli {
            return Err(SliceGridSnapError::ThresholdInvariantViolated {
                candidate_id: slice.candidate_id,
                strength_milli: slice.strength_milli,
                threshold_milli: policy.sensitivity_threshold_milli,
            });
        }
        let zc_abs = slice.zero_cross_sample.abs_diff(slice.detected_sample);
        if zc_abs > policy.max_zero_cross_offset_samples {
            return Err(SliceGridSnapError::ZeroCrossInvariantViolated {
                candidate_id: slice.candidate_id,
                offset_abs: zc_abs,
                max_offset: policy.max_zero_cross_offset_samples,
            });
        }
        if policy.grid_quantum_samples > 0 {
            let grid_abs = slice.snapped_sample.abs_diff(slice.zero_cross_sample);
            if grid_abs > policy.max_grid_snap_offset_samples {
                return Err(SliceGridSnapError::GridSnapInvariantViolated {
                    candidate_id: slice.candidate_id,
                    offset_abs: grid_abs,
                    max_offset: policy.max_grid_snap_offset_samples,
                });
            }
        }
    }

    for pair in slices.windows(2) {
        let prev = pair[0];
        let next = pair[1];
        if next.snapped_sample < prev.snapped_sample {
            return Err(SliceGridSnapError::NonMonotonicSlices {
                prev_sample: prev.snapped_sample,
                next_sample: next.snapped_sample,
            });
        }
        let gap = next.snapped_sample - prev.snapped_sample;
        if gap < policy.min_spacing_samples {
            return Err(SliceGridSnapError::SpacingInvariantViolated {
                prev_id: prev.candidate_id,
                next_id: next.candidate_id,
                gap_samples: gap,
                min_spacing: policy.min_spacing_samples,
            });
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests;
