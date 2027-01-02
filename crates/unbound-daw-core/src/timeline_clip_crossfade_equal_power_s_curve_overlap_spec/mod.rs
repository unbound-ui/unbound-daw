use core::f64::consts::FRAC_PI_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurveKind {
    EqualPower,
    EqualGain,
    SCurve,
    EqualPowerSCurve,
}

impl CrossfadeCurveKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率曲线",
            Self::EqualGain => "等增益线性曲线",
            Self::SCurve => "S 曲线平滑过渡",
            Self::EqualPowerSCurve => "等功率 S 曲线复合过渡",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OverlapClipPolicy {
    SymmetricTrim,
    PreserveIncomingStart,
    PreserveOutgoingEnd,
    ClampToAvailableOverlap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BoundaryClipReason {
    NoOverlap,
    ClampedToOverlap,
    ClampedToOutgoingLength,
    ClampedToIncomingLength,
    ClampedToOutgoingHandle,
    ClampedToIncomingHandle,
    ClampedToMinRemaining,
    ClampedToMaxDuration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrossfadeSpecError {
    EmptyClipId,
    EmptyTrackId,
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidClipSpan {
        clip_id: String,
        start_sample: u64,
        end_sample: u64,
    },
    TrackMismatch {
        outgoing_track_id: String,
        incoming_track_id: String,
    },
    DuplicateClipId {
        clip_id: String,
    },
    LockedClipConflict {
        clip_id: String,
    },
    InvalidPosition {
        position_t: String,
    },
    InvalidTolerance {
        field: &'static str,
        value: String,
    },
    InvalidAsymmetryBias {
        bias: String,
    },
    InvalidSegmentCount {
        segments: usize,
    },
    ReversedClipOrder {
        outgoing_clip_id: String,
        incoming_clip_id: String,
    },
    EmptyClipList,
    InvalidMinRemaining {
        min_remaining_clip_samples: u64,
        clip_id: String,
        clip_length: u64,
    },
}

impl fmt::Display for CrossfadeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClipId => write!(f, "片段标识不能为空"),
            Self::EmptyTrackId => write!(f, "轨道标识不能为空"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率必须大于 0，当前值为 {sample_rate_hz}")
            }
            Self::InvalidClipSpan {
                clip_id,
                start_sample,
                end_sample,
            } => write!(
                f,
                "片段 {clip_id} 的时间范围无效：起始 {start_sample} 大于或等于结束 {end_sample}"
            ),
            Self::TrackMismatch {
                outgoing_track_id,
                incoming_track_id,
            } => write!(
                f,
                "相邻片段不属于同一轨道：淡出轨 {outgoing_track_id} 与淡入轨 {incoming_track_id}"
            ),
            Self::DuplicateClipId { clip_id } => {
                write!(f, "轨道内存在重复的片段标识：{clip_id}")
            }
            Self::LockedClipConflict { clip_id } => {
                write!(f, "片段 {clip_id} 已锁定，无法执行重叠边界裁切")
            }
            Self::InvalidPosition { position_t } => {
                write!(
                    f,
                    "交叉淡变归一化位置必须位于 [0.0, 1.0]，当前值为 {position_t}"
                )
            }
            Self::InvalidTolerance { field, value } => {
                write!(
                    f,
                    "容差参数 {field} 必须为有限且大于或等于 0 的数值，当前值为 {value}"
                )
            }
            Self::InvalidAsymmetryBias { bias } => {
                write!(f, "非对称偏置必须位于 [-1.0, 1.0]，当前值为 {bias}")
            }
            Self::InvalidSegmentCount { segments } => {
                write!(f, "曲线采样段数必须大于 0，当前值为 {segments}")
            }
            Self::ReversedClipOrder {
                outgoing_clip_id,
                incoming_clip_id,
            } => write!(
                f,
                "相邻片段顺序无效：淡出片段 {outgoing_clip_id} 起始位置晚于淡入片段 {incoming_clip_id}"
            ),
            Self::EmptyClipList => write!(f, "待审计的片段列表不能为空"),
            Self::InvalidMinRemaining {
                min_remaining_clip_samples,
                clip_id,
                clip_length,
            } => write!(
                f,
                "片段 {clip_id} 长度 {clip_length} 小于最小保留长度 {min_remaining_clip_samples}"
            ),
        }
    }
}

impl std::error::Error for CrossfadeSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClipSpan {
    pub clip_id: String,
    pub track_id: String,
    pub timeline_start_sample: u64,
    pub timeline_end_sample: u64,
    pub source_head_handle_samples: u64,
    pub source_tail_handle_samples: u64,
    pub locked: bool,
}

impl TimelineClipSpan {
    pub fn length_samples(&self) -> u64 {
        self.timeline_end_sample
            .saturating_sub(self.timeline_start_sample)
    }

    pub fn validate(&self) -> Result<(), CrossfadeSpecError> {
        if self.clip_id.trim().is_empty() {
            return Err(CrossfadeSpecError::EmptyClipId);
        }
        if self.track_id.trim().is_empty() {
            return Err(CrossfadeSpecError::EmptyTrackId);
        }
        if self.timeline_start_sample >= self.timeline_end_sample {
            return Err(CrossfadeSpecError::InvalidClipSpan {
                clip_id: self.clip_id.clone(),
                start_sample: self.timeline_start_sample,
                end_sample: self.timeline_end_sample,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutoCrossfadeSpecConfig {
    pub curve: CrossfadeCurveKind,
    pub policy: OverlapClipPolicy,
    pub requested_duration_samples: u64,
    pub min_remaining_clip_samples: u64,
    pub max_crossfade_samples: u64,
    pub sample_rate_hz: u32,
    pub power_tolerance: f64,
    pub gain_tolerance: f64,
    pub asymmetry_bias: f64,
}

impl AutoCrossfadeSpecConfig {
    pub fn default_spec() -> Self {
        Self {
            curve: CrossfadeCurveKind::EqualPower,
            policy: OverlapClipPolicy::SymmetricTrim,
            requested_duration_samples: 480,
            min_remaining_clip_samples: 64,
            max_crossfade_samples: 48_000,
            sample_rate_hz: 48_000,
            power_tolerance: 1e-9,
            gain_tolerance: 1e-9,
            asymmetry_bias: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), CrossfadeSpecError> {
        if self.sample_rate_hz == 0 {
            return Err(CrossfadeSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.power_tolerance.is_finite() || self.power_tolerance < 0.0 {
            return Err(CrossfadeSpecError::InvalidTolerance {
                field: "power_tolerance",
                value: format!("{}", self.power_tolerance),
            });
        }
        if !self.gain_tolerance.is_finite() || self.gain_tolerance < 0.0 {
            return Err(CrossfadeSpecError::InvalidTolerance {
                field: "gain_tolerance",
                value: format!("{}", self.gain_tolerance),
            });
        }
        if !self.asymmetry_bias.is_finite() || !(-1.0..=1.0).contains(&self.asymmetry_bias) {
            return Err(CrossfadeSpecError::InvalidAsymmetryBias {
                bias: format!("{}", self.asymmetry_bias),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeGainPair {
    pub position_t: f64,
    pub outgoing_gain: f64,
    pub incoming_gain: f64,
    pub gain_sum: f64,
    pub power_sum: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverlapBoundaryResult {
    pub pair_key: String,
    pub track_id: String,
    pub outgoing_clip_id: String,
    pub incoming_clip_id: String,
    pub curve: CrossfadeCurveKind,
    pub policy: OverlapClipPolicy,
    pub fade_start_sample: u64,
    pub fade_end_sample: u64,
    pub effective_duration_samples: u64,
    pub outgoing_effective_end_sample: u64,
    pub incoming_effective_start_sample: u64,
    pub clipped_outgoing_tail_samples: u64,
    pub clipped_incoming_head_samples: u64,
    pub clip_reasons: BTreeSet<BoundaryClipReason>,
    pub boundary_start_gain: CrossfadeGainPair,
    pub boundary_mid_gain: CrossfadeGainPair,
    pub boundary_end_gain: CrossfadeGainPair,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackCrossfadeAuditReport {
    pub track_id: String,
    pub results: Vec<OverlapBoundaryResult>,
    pub curve_counts: BTreeMap<CrossfadeCurveKind, usize>,
    pub reason_counts: BTreeMap<BoundaryClipReason, usize>,
    pub total_fade_samples: u64,
    pub has_boundary_violation: bool,
}

fn smoothstep_cubic(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

pub fn evaluate_crossfade_gain(
    curve: CrossfadeCurveKind,
    position_t: f64,
) -> Result<CrossfadeGainPair, CrossfadeSpecError> {
    if !position_t.is_finite() || !(0.0..=1.0).contains(&position_t) {
        return Err(CrossfadeSpecError::InvalidPosition {
            position_t: format!("{position_t}"),
        });
    }
    let (outgoing_gain, incoming_gain) = match curve {
        CrossfadeCurveKind::EqualPower => {
            let theta = position_t * FRAC_PI_2;
            (theta.cos(), theta.sin())
        }
        CrossfadeCurveKind::EqualGain => (1.0 - position_t, position_t),
        CrossfadeCurveKind::SCurve => {
            let shaped = smoothstep_cubic(position_t);
            (1.0 - shaped, shaped)
        }
        CrossfadeCurveKind::EqualPowerSCurve => {
            let shaped = smoothstep_cubic(position_t);
            let theta = shaped * FRAC_PI_2;
            (theta.cos(), theta.sin())
        }
    };
    let gain_sum = outgoing_gain + incoming_gain;
    let power_sum = outgoing_gain * outgoing_gain + incoming_gain * incoming_gain;
    Ok(CrossfadeGainPair {
        position_t,
        outgoing_gain,
        incoming_gain,
        gain_sum,
        power_sum,
    })
}

pub fn sample_crossfade_curve(
    curve: CrossfadeCurveKind,
    segments: usize,
) -> Result<Vec<CrossfadeGainPair>, CrossfadeSpecError> {
    if segments == 0 {
        return Err(CrossfadeSpecError::InvalidSegmentCount { segments });
    }
    let mut samples = Vec::with_capacity(segments + 1);
    let denom = segments as f64;
    for index in 0..=segments {
        let t = (index as f64) / denom;
        samples.push(evaluate_crossfade_gain(curve, t)?);
    }
    Ok(samples)
}

pub fn verify_curve_invariants(
    curve: CrossfadeCurveKind,
    sample_count: usize,
    power_tolerance: f64,
    gain_tolerance: f64,
) -> Result<bool, CrossfadeSpecError> {
    if !power_tolerance.is_finite() || power_tolerance < 0.0 {
        return Err(CrossfadeSpecError::InvalidTolerance {
            field: "power_tolerance",
            value: format!("{power_tolerance}"),
        });
    }
    if !gain_tolerance.is_finite() || gain_tolerance < 0.0 {
        return Err(CrossfadeSpecError::InvalidTolerance {
            field: "gain_tolerance",
            value: format!("{gain_tolerance}"),
        });
    }
    let points = sample_crossfade_curve(curve, sample_count)?;
    for point in points {
        if point.outgoing_gain < -1e-12 || point.incoming_gain < -1e-12 {
            return Ok(false);
        }
        match curve {
            CrossfadeCurveKind::EqualPower | CrossfadeCurveKind::EqualPowerSCurve => {
                if (point.power_sum - 1.0).abs() > power_tolerance {
                    return Ok(false);
                }
            }
            CrossfadeCurveKind::EqualGain | CrossfadeCurveKind::SCurve => {
                if (point.gain_sum - 1.0).abs() > gain_tolerance {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}

pub fn format_duration_ms(samples: u64, sample_rate_hz: u32) -> Result<f64, CrossfadeSpecError> {
    if sample_rate_hz == 0 {
        return Err(CrossfadeSpecError::InvalidSampleRate { sample_rate_hz });
    }
    Ok((samples as f64) * 1000.0 / (sample_rate_hz as f64))
}

fn compute_overlap_range(
    outgoing: &TimelineClipSpan,
    incoming: &TimelineClipSpan,
) -> (u64, u64, u64) {
    let overlap_start = outgoing
        .timeline_start_sample
        .max(incoming.timeline_start_sample);
    let overlap_end = outgoing
        .timeline_end_sample
        .min(incoming.timeline_end_sample);
    let overlap_len = overlap_end.saturating_sub(overlap_start);
    (overlap_start, overlap_end, overlap_len)
}

pub fn resolve_pair_crossfade(
    outgoing: &TimelineClipSpan,
    incoming: &TimelineClipSpan,
    config: &AutoCrossfadeSpecConfig,
) -> Result<OverlapBoundaryResult, CrossfadeSpecError> {
    outgoing.validate()?;
    incoming.validate()?;
    config.validate()?;

    if outgoing.track_id != incoming.track_id {
        return Err(CrossfadeSpecError::TrackMismatch {
            outgoing_track_id: outgoing.track_id.clone(),
            incoming_track_id: incoming.track_id.clone(),
        });
    }
    if outgoing.clip_id == incoming.clip_id {
        return Err(CrossfadeSpecError::DuplicateClipId {
            clip_id: outgoing.clip_id.clone(),
        });
    }
    if outgoing.timeline_start_sample > incoming.timeline_start_sample {
        return Err(CrossfadeSpecError::ReversedClipOrder {
            outgoing_clip_id: outgoing.clip_id.clone(),
            incoming_clip_id: incoming.clip_id.clone(),
        });
    }

    let outgoing_len = outgoing.length_samples();
    let incoming_len = incoming.length_samples();
    if outgoing_len < config.min_remaining_clip_samples {
        return Err(CrossfadeSpecError::InvalidMinRemaining {
            min_remaining_clip_samples: config.min_remaining_clip_samples,
            clip_id: outgoing.clip_id.clone(),
            clip_length: outgoing_len,
        });
    }
    if incoming_len < config.min_remaining_clip_samples {
        return Err(CrossfadeSpecError::InvalidMinRemaining {
            min_remaining_clip_samples: config.min_remaining_clip_samples,
            clip_id: incoming.clip_id.clone(),
            clip_length: incoming_len,
        });
    }

    let (overlap_start, overlap_end, overlap_len) = compute_overlap_range(outgoing, incoming);
    let mut clip_reasons = BTreeSet::new();

    if overlap_len > 0 && (outgoing.locked || incoming.locked) {
        let locked_id = if outgoing.locked {
            outgoing.clip_id.clone()
        } else {
            incoming.clip_id.clone()
        };
        return Err(CrossfadeSpecError::LockedClipConflict { clip_id: locked_id });
    }

    let mut effective_duration = config.requested_duration_samples;
    if overlap_len == 0 && config.policy == OverlapClipPolicy::ClampToAvailableOverlap {
        effective_duration = 0;
        clip_reasons.insert(BoundaryClipReason::NoOverlap);
    } else if overlap_len > 0 && config.policy == OverlapClipPolicy::ClampToAvailableOverlap {
        if effective_duration > overlap_len {
            effective_duration = overlap_len;
            clip_reasons.insert(BoundaryClipReason::ClampedToOverlap);
        }
    }

    if effective_duration > config.max_crossfade_samples {
        effective_duration = config.max_crossfade_samples;
        clip_reasons.insert(BoundaryClipReason::ClampedToMaxDuration);
    }

    if effective_duration > outgoing_len {
        effective_duration = outgoing_len;
        clip_reasons.insert(BoundaryClipReason::ClampedToOutgoingLength);
    }
    if effective_duration > incoming_len {
        effective_duration = incoming_len;
        clip_reasons.insert(BoundaryClipReason::ClampedToIncomingLength);
    }

    let max_out_by_remaining = outgoing_len.saturating_sub(config.min_remaining_clip_samples);
    let max_in_by_remaining = incoming_len.saturating_sub(config.min_remaining_clip_samples);

    let (fade_start_sample, fade_end_sample) = if effective_duration == 0 {
        let anchor = if overlap_len > 0 {
            overlap_start.saturating_add(overlap_len / 2)
        } else {
            outgoing.timeline_end_sample
        };
        (anchor, anchor)
    } else if overlap_len > 0 {
        let max_by_handles = match config.policy {
            OverlapClipPolicy::ClampToAvailableOverlap => overlap_len,
            OverlapClipPolicy::PreserveIncomingStart
            | OverlapClipPolicy::PreserveOutgoingEnd
            | OverlapClipPolicy::SymmetricTrim => overlap_len.saturating_add(
                outgoing
                    .source_tail_handle_samples
                    .min(incoming.source_head_handle_samples),
            ),
        };
        if effective_duration > max_by_handles {
            if outgoing.source_tail_handle_samples < incoming.source_head_handle_samples {
                clip_reasons.insert(BoundaryClipReason::ClampedToOutgoingHandle);
            } else {
                clip_reasons.insert(BoundaryClipReason::ClampedToIncomingHandle);
            }
            effective_duration = max_by_handles;
        }
        let max_fade_from_remaining = max_out_by_remaining
            .saturating_add(max_in_by_remaining)
            .max(overlap_len);
        if effective_duration > max_fade_from_remaining {
            effective_duration = max_fade_from_remaining;
            clip_reasons.insert(BoundaryClipReason::ClampedToMinRemaining);
        }
        match config.policy {
            OverlapClipPolicy::PreserveIncomingStart => {
                let start = incoming.timeline_start_sample;
                let end = start.saturating_add(effective_duration);
                (start, end)
            }
            OverlapClipPolicy::PreserveOutgoingEnd => {
                let end = outgoing.timeline_end_sample;
                let start = end.saturating_sub(effective_duration);
                (start, end)
            }
            OverlapClipPolicy::ClampToAvailableOverlap => {
                let span = overlap_end.saturating_sub(overlap_start);
                let extra = span.saturating_sub(effective_duration);
                let shift_ratio = (config.asymmetry_bias + 1.0) * 0.5;
                let left_offset = ((extra as f64) * shift_ratio).round() as u64;
                let start = overlap_start.saturating_add(left_offset);
                let end = start.saturating_add(effective_duration);
                (start, end)
            }
            OverlapClipPolicy::SymmetricTrim => {
                let center = overlap_start.saturating_add(overlap_len / 2);
                let bias_shift =
                    ((effective_duration as f64) * config.asymmetry_bias * 0.5).round() as i64;
                let half = effective_duration / 2;
                let raw_start = (center as i128) - (half as i128) - (bias_shift as i128);
                let min_start = outgoing
                    .timeline_start_sample
                    .saturating_add(config.min_remaining_clip_samples);
                let max_end = incoming
                    .timeline_end_sample
                    .saturating_sub(config.min_remaining_clip_samples);
                let start_i128 = raw_start.max(outgoing.timeline_start_sample as i128);
                let mut start = start_i128.max(0) as u64;
                let mut end = start.saturating_add(effective_duration);
                if end > incoming.timeline_end_sample {
                    end = incoming.timeline_end_sample;
                    start = end.saturating_sub(effective_duration);
                }
                if start < min_start && min_start.saturating_add(effective_duration) <= max_end {
                    start = min_start;
                    end = start.saturating_add(effective_duration);
                }
                (start, end)
            }
        }
    } else {
        let gap = incoming
            .timeline_start_sample
            .saturating_sub(outgoing.timeline_end_sample);
        if gap > 0 {
            clip_reasons.insert(BoundaryClipReason::NoOverlap);
            (outgoing.timeline_end_sample, outgoing.timeline_end_sample)
        } else {
            let max_out_extend = outgoing.source_tail_handle_samples.min(max_in_by_remaining);
            let max_in_extend = incoming
                .source_head_handle_samples
                .min(max_out_by_remaining);
            let mut left_needed = effective_duration / 2;
            let mut right_needed = effective_duration.saturating_sub(left_needed);
            if config.policy == OverlapClipPolicy::PreserveIncomingStart {
                left_needed = 0;
                right_needed = effective_duration;
            } else if config.policy == OverlapClipPolicy::PreserveOutgoingEnd {
                left_needed = effective_duration;
                right_needed = 0;
            }
            if left_needed > max_in_extend {
                left_needed = max_in_extend;
                clip_reasons.insert(BoundaryClipReason::ClampedToIncomingHandle);
            }
            if right_needed > max_out_extend {
                right_needed = max_out_extend;
                clip_reasons.insert(BoundaryClipReason::ClampedToOutgoingHandle);
            }
            let start = outgoing.timeline_end_sample.saturating_sub(left_needed);
            let end = incoming.timeline_start_sample.saturating_add(right_needed);
            (start, end)
        }
    };

    let final_duration = fade_end_sample.saturating_sub(fade_start_sample);
    let clipped_outgoing_tail_samples =
        outgoing.timeline_end_sample.saturating_sub(fade_end_sample);
    let clipped_incoming_head_samples =
        fade_start_sample.saturating_sub(incoming.timeline_start_sample);
    let pair_key = format!(
        "{}:{}->{}",
        outgoing.track_id, outgoing.clip_id, incoming.clip_id
    );

    Ok(OverlapBoundaryResult {
        pair_key,
        track_id: outgoing.track_id.clone(),
        outgoing_clip_id: outgoing.clip_id.clone(),
        incoming_clip_id: incoming.clip_id.clone(),
        curve: config.curve,
        policy: config.policy,
        fade_start_sample,
        fade_end_sample,
        effective_duration_samples: final_duration,
        outgoing_effective_end_sample: fade_end_sample,
        incoming_effective_start_sample: fade_start_sample,
        clipped_outgoing_tail_samples,
        clipped_incoming_head_samples,
        clip_reasons,
        boundary_start_gain: evaluate_crossfade_gain(config.curve, 0.0)?,
        boundary_mid_gain: evaluate_crossfade_gain(config.curve, 0.5)?,
        boundary_end_gain: evaluate_crossfade_gain(config.curve, 1.0)?,
    })
}

pub fn audit_track_crossfades(
    clips: &[TimelineClipSpan],
    config: &AutoCrossfadeSpecConfig,
) -> Result<TrackCrossfadeAuditReport, CrossfadeSpecError> {
    config.validate()?;
    if clips.is_empty() {
        return Err(CrossfadeSpecError::EmptyClipList);
    }

    let mut seen_ids = BTreeSet::new();
    let track_id = clips[0].track_id.clone();
    let mut ordered: Vec<&TimelineClipSpan> = Vec::with_capacity(clips.len());

    for clip in clips {
        clip.validate()?;
        if clip.track_id != track_id {
            return Err(CrossfadeSpecError::TrackMismatch {
                outgoing_track_id: track_id,
                incoming_track_id: clip.track_id.clone(),
            });
        }
        if !seen_ids.insert(clip.clip_id.clone()) {
            return Err(CrossfadeSpecError::DuplicateClipId {
                clip_id: clip.clip_id.clone(),
            });
        }
        ordered.push(clip);
    }

    ordered.sort_by_key(|clip| (clip.timeline_start_sample, clip.timeline_end_sample));

    let mut results = Vec::with_capacity(ordered.len().saturating_sub(1));
    let mut curve_counts: BTreeMap<CrossfadeCurveKind, usize> = BTreeMap::new();
    let mut reason_counts: BTreeMap<BoundaryClipReason, usize> = BTreeMap::new();
    let mut total_fade_samples: u64 = 0;
    let mut has_boundary_violation = false;

    for pair in ordered.windows(2) {
        let res = resolve_pair_crossfade(pair[0], pair[1], config)?;
        *curve_counts.entry(res.curve).or_insert(0) += 1;
        for reason in &res.clip_reasons {
            *reason_counts.entry(*reason).or_insert(0) += 1;
            if *reason == BoundaryClipReason::ClampedToMinRemaining
                || *reason == BoundaryClipReason::ClampedToOutgoingLength
                || *reason == BoundaryClipReason::ClampedToIncomingLength
            {
                has_boundary_violation = true;
            }
        }
        total_fade_samples = total_fade_samples.saturating_add(res.effective_duration_samples);
        results.push(res);
    }

    Ok(TrackCrossfadeAuditReport {
        track_id,
        results,
        curve_counts,
        reason_counts,
        total_fade_samples,
        has_boundary_violation,
    })
}

#[cfg(test)]
mod tests;
