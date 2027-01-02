use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
    Exponential,
    Logarithmic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ZeroCrossingMode {
    Disabled,
    NearestWithinWindow,
    RequireStrict,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpliceGuardPolicy {
    pub sample_rate_hz: u32,
    pub min_crossfade_frames: u64,
    pub max_crossfade_frames: u64,
    pub default_curve: CrossfadeCurve,
    pub zero_crossing_mode: ZeroCrossingMode,
    pub zero_crossing_search_window_frames: u64,
    pub max_zero_crossing_residual: f64,
    pub max_dc_step_amplitude: f64,
    pub allow_phase_polarity_mismatch: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeSlice {
    pub take_id: String,
    pub lane_index: u32,
    pub timeline_start_frame: u64,
    pub timeline_end_frame: u64,
    pub source_offset_frame: u64,
    pub head_handle_frames: u64,
    pub tail_handle_frames: u64,
    pub polarity_inverted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpliceCandidate {
    pub splice_id: String,
    pub outgoing_take_id: String,
    pub incoming_take_id: String,
    pub splice_frame: u64,
    pub crossfade_frames: u64,
    pub curve: CrossfadeCurve,
    pub outgoing_edge_sample: f64,
    pub incoming_edge_sample: f64,
    pub window_origin_frame: u64,
    pub outgoing_samples: Vec<f64>,
    pub incoming_samples: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZeroCrossingPoint {
    pub frame: u64,
    pub offset_from_target: i64,
    pub residual_amplitude: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpliceValidationOutcome {
    pub splice_id: String,
    pub adjusted_splice_frame: u64,
    pub effective_crossfade_frames: u64,
    pub curve: CrossfadeCurve,
    pub edge_dc_step: f64,
    pub outgoing_zero_crossing: Option<ZeroCrossingPoint>,
    pub incoming_zero_crossing: Option<ZeroCrossingPoint>,
    pub midpoint_fade_out_gain: f64,
    pub midpoint_fade_in_gain: f64,
    pub polarity_warning: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompSpliceAuditReport {
    pub total_takes: usize,
    pub total_splices: usize,
    pub outcomes: BTreeMap<String, SpliceValidationOutcome>,
    pub covered_lanes: BTreeSet<u32>,
    pub referenced_takes: BTreeSet<String>,
    pub polarity_mismatch_splices: BTreeSet<String>,
    pub total_crossfade_frames: u64,
    pub max_dc_step: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SpliceError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidCrossfadeBounds {
        min_frames: u64,
        max_frames: u64,
    },
    InvalidResidualThreshold {
        value: f64,
    },
    InvalidDcStepThreshold {
        value: f64,
    },
    EmptyIdentifier {
        field_label: &'static str,
    },
    DuplicateTakeId {
        take_id: String,
    },
    DuplicateSpliceId {
        splice_id: String,
    },
    UnknownTakeReference {
        splice_id: String,
        take_id: String,
    },
    SelfSpliceNotAllowed {
        splice_id: String,
        take_id: String,
    },
    InvalidTakeRange {
        take_id: String,
        start_frame: u64,
        end_frame: u64,
    },
    TakeDiscontinuity {
        splice_id: String,
        outgoing_end: u64,
        incoming_start: u64,
    },
    SpliceFrameOutOfBounds {
        splice_id: String,
        splice_frame: u64,
        expected_frame: u64,
    },
    CrossfadeOutOfBounds {
        splice_id: String,
        frames: u64,
        min_frames: u64,
        max_frames: u64,
    },
    InsufficientHandleFrames {
        splice_id: String,
        take_id: String,
        required: u64,
        available: u64,
    },
    NonFiniteSample {
        context: &'static str,
    },
    ProgressOutOfRange {
        progress: f64,
    },
    DcStepExceeded {
        splice_id: String,
        dc_step: f64,
        limit: f64,
    },
    ZeroCrossingMissing {
        splice_id: String,
        side: &'static str,
        target_frame: u64,
        window_frames: u64,
    },
    PolarityMismatchForbidden {
        splice_id: String,
        outgoing_take_id: String,
        incoming_take_id: String,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for SpliceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出允许范围（8000-384000 赫兹）：{sample_rate_hz}"
                )
            }
            Self::InvalidCrossfadeBounds {
                min_frames,
                max_frames,
            } => {
                write!(
                    f,
                    "交叉淡入淡出帧数边界无效：最小值 {min_frames}，最大值 {max_frames}"
                )
            }
            Self::InvalidResidualThreshold { value } => {
                write!(f, "过零点残余幅度阈值无效（须为 0.0-1.0 有限数）：{value}")
            }
            Self::InvalidDcStepThreshold { value } => {
                write!(f, "直流阶跃阈值无效（须为 (0.0, 2.0] 有限数）：{value}")
            }
            Self::EmptyIdentifier { field_label } => {
                write!(f, "标识字段不能为空：{field_label}")
            }
            Self::DuplicateTakeId { take_id } => {
                write!(f, "检测到重复的演奏片段标识：{take_id}")
            }
            Self::DuplicateSpliceId { splice_id } => {
                write!(f, "检测到重复的拼接点标识：{splice_id}")
            }
            Self::UnknownTakeReference { splice_id, take_id } => {
                write!(f, "拼接点 {splice_id} 引用了不存在的片段：{take_id}")
            }
            Self::SelfSpliceNotAllowed { splice_id, take_id } => {
                write!(f, "拼接点 {splice_id} 不允许同一片段自身拼接：{take_id}")
            }
            Self::InvalidTakeRange {
                take_id,
                start_frame,
                end_frame,
            } => {
                write!(
                    f,
                    "片段 {take_id} 时间范围无效：起点 {start_frame} 须小于终点 {end_frame}"
                )
            }
            Self::TakeDiscontinuity {
                splice_id,
                outgoing_end,
                incoming_start,
            } => {
                write!(
                    f,
                    "拼接点 {splice_id} 前后片段不连续：前段终点 {outgoing_end}，后段起点 {incoming_start}"
                )
            }
            Self::SpliceFrameOutOfBounds {
                splice_id,
                splice_frame,
                expected_frame,
            } => {
                write!(
                    f,
                    "拼接点 {splice_id} 位置不匹配：实际帧 {splice_frame}，预期帧 {expected_frame}"
                )
            }
            Self::CrossfadeOutOfBounds {
                splice_id,
                frames,
                min_frames,
                max_frames,
            } => {
                write!(
                    f,
                    "拼接点 {splice_id} 交叉淡入淡出帧数 {frames} 超出范围 [{min_frames}, {max_frames}]"
                )
            }
            Self::InsufficientHandleFrames {
                splice_id,
                take_id,
                required,
                available,
            } => {
                write!(
                    f,
                    "拼接点 {splice_id} 片段 {take_id} 余量帧不足：需要 {required}，可用 {available}"
                )
            }
            Self::NonFiniteSample { context } => {
                write!(f, "音频采样包含非有限数值：{context}")
            }
            Self::ProgressOutOfRange { progress } => {
                write!(f, "淡入淡出归一化进度超出 [0.0, 1.0]：{progress}")
            }
            Self::DcStepExceeded {
                splice_id,
                dc_step,
                limit,
            } => {
                write!(
                    f,
                    "拼接点 {splice_id} 边界直流阶跃 {dc_step:.6} 超过阈值 {limit:.6}"
                )
            }
            Self::ZeroCrossingMissing {
                splice_id,
                side,
                target_frame,
                window_frames,
            } => {
                write!(
                    f,
                    "拼接点 {splice_id} {side}在目标帧 {target_frame} 的 ±{window_frames} 帧窗口内未找到有效过零点"
                )
            }
            Self::PolarityMismatchForbidden {
                splice_id,
                outgoing_take_id,
                incoming_take_id,
            } => {
                write!(
                    f,
                    "拼接点 {splice_id} 检测到反相冲突：{outgoing_take_id} 与 {incoming_take_id}"
                )
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "帧数计算发生溢出：{context}")
            }
        }
    }
}

impl std::error::Error for SpliceError {}

pub fn validate_policy(policy: &SpliceGuardPolicy) -> Result<(), SpliceError> {
    if !(8_000..=384_000).contains(&policy.sample_rate_hz) {
        return Err(SpliceError::InvalidSampleRate {
            sample_rate_hz: policy.sample_rate_hz,
        });
    }
    if policy.min_crossfade_frames == 0 || policy.max_crossfade_frames < policy.min_crossfade_frames
    {
        return Err(SpliceError::InvalidCrossfadeBounds {
            min_frames: policy.min_crossfade_frames,
            max_frames: policy.max_crossfade_frames,
        });
    }
    if !policy.max_zero_crossing_residual.is_finite()
        || !(0.0..=1.0).contains(&policy.max_zero_crossing_residual)
    {
        return Err(SpliceError::InvalidResidualThreshold {
            value: policy.max_zero_crossing_residual,
        });
    }
    if !policy.max_dc_step_amplitude.is_finite()
        || policy.max_dc_step_amplitude <= 0.0
        || policy.max_dc_step_amplitude > 2.0
    {
        return Err(SpliceError::InvalidDcStepThreshold {
            value: policy.max_dc_step_amplitude,
        });
    }
    Ok(())
}

pub fn validate_take_slice(take: &TakeSlice) -> Result<(), SpliceError> {
    if take.take_id.trim().is_empty() {
        return Err(SpliceError::EmptyIdentifier {
            field_label: "演奏片段标识",
        });
    }
    if take.timeline_start_frame >= take.timeline_end_frame {
        return Err(SpliceError::InvalidTakeRange {
            take_id: take.take_id.clone(),
            start_frame: take.timeline_start_frame,
            end_frame: take.timeline_end_frame,
        });
    }
    Ok(())
}

pub fn evaluate_curve_gains(
    curve: CrossfadeCurve,
    progress: f64,
) -> Result<(f64, f64), SpliceError> {
    if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
        return Err(SpliceError::ProgressOutOfRange { progress });
    }
    let gains = match curve {
        CrossfadeCurve::Linear => (1.0 - progress, progress),
        CrossfadeCurve::EqualPower => {
            let angle = progress * FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        CrossfadeCurve::SCurve => {
            let smooth = progress * progress * (3.0 - 2.0 * progress);
            (1.0 - smooth, smooth)
        }
        CrossfadeCurve::Exponential => {
            let out_gain = (1.0 - progress).powi(2);
            let in_gain = progress.powi(2);
            (out_gain, in_gain)
        }
        CrossfadeCurve::Logarithmic => {
            let out_gain = (1.0 - progress).sqrt();
            let in_gain = progress.sqrt();
            (out_gain, in_gain)
        }
    };
    Ok(gains)
}

pub fn find_nearest_zero_crossing(
    samples: &[f64],
    origin_frame: u64,
    target_frame: u64,
    max_window_frames: u64,
    max_residual: f64,
) -> Result<Option<ZeroCrossingPoint>, SpliceError> {
    for &sample in samples {
        if !sample.is_finite() {
            return Err(SpliceError::NonFiniteSample {
                context: "过零点检测窗口",
            });
        }
    }
    if samples.len() < 2 {
        return Ok(None);
    }
    let mut best: Option<(u64, f64, ZeroCrossingPoint)> = None;
    for idx in 0..(samples.len() - 1) {
        let a = samples[idx];
        let b = samples[idx + 1];
        let crosses = (a == 0.0) || (b == 0.0) || ((a < 0.0 && b > 0.0) || (a > 0.0 && b < 0.0));
        if !crosses {
            continue;
        }
        let chosen_offset = if a.abs() <= b.abs() { idx } else { idx + 1 };
        let residual = samples[chosen_offset].abs();
        if residual > max_residual {
            continue;
        }
        let offset_u64 =
            u64::try_from(chosen_offset).map_err(|_| SpliceError::ArithmeticOverflow {
                context: "过零点偏移索引转换",
            })?;
        let frame =
            origin_frame
                .checked_add(offset_u64)
                .ok_or(SpliceError::ArithmeticOverflow {
                    context: "过零点绝对帧计算",
                })?;
        let distance = frame.abs_diff(target_frame);
        if distance > max_window_frames {
            continue;
        }
        let signed_diff = if frame >= target_frame {
            i64::try_from(distance).map_err(|_| SpliceError::ArithmeticOverflow {
                context: "过零点正偏移转换",
            })?
        } else {
            let pos = i64::try_from(distance).map_err(|_| SpliceError::ArithmeticOverflow {
                context: "过零点负偏移转换",
            })?;
            pos.checked_neg().ok_or(SpliceError::ArithmeticOverflow {
                context: "过零点负偏移取反",
            })?
        };
        let point = ZeroCrossingPoint {
            frame,
            offset_from_target: signed_diff,
            residual_amplitude: residual,
        };
        let should_replace = match &best {
            None => true,
            Some((best_dist, best_res, _)) => {
                distance < *best_dist || (distance == *best_dist && residual < *best_res)
            }
        };
        if should_replace {
            best = Some((distance, residual, point));
        }
    }
    Ok(best.map(|(_, _, pt)| pt))
}

pub fn validate_splice(
    policy: &SpliceGuardPolicy,
    outgoing: &TakeSlice,
    incoming: &TakeSlice,
    splice: &SpliceCandidate,
) -> Result<SpliceValidationOutcome, SpliceError> {
    validate_policy(policy)?;
    validate_take_slice(outgoing)?;
    validate_take_slice(incoming)?;
    if splice.splice_id.trim().is_empty() {
        return Err(SpliceError::EmptyIdentifier {
            field_label: "拼接点标识",
        });
    }
    if splice.outgoing_take_id != outgoing.take_id {
        return Err(SpliceError::UnknownTakeReference {
            splice_id: splice.splice_id.clone(),
            take_id: splice.outgoing_take_id.clone(),
        });
    }
    if splice.incoming_take_id != incoming.take_id {
        return Err(SpliceError::UnknownTakeReference {
            splice_id: splice.splice_id.clone(),
            take_id: splice.incoming_take_id.clone(),
        });
    }
    if outgoing.take_id == incoming.take_id {
        return Err(SpliceError::SelfSpliceNotAllowed {
            splice_id: splice.splice_id.clone(),
            take_id: outgoing.take_id.clone(),
        });
    }
    if outgoing.timeline_end_frame != incoming.timeline_start_frame {
        return Err(SpliceError::TakeDiscontinuity {
            splice_id: splice.splice_id.clone(),
            outgoing_end: outgoing.timeline_end_frame,
            incoming_start: incoming.timeline_start_frame,
        });
    }
    if splice.splice_frame != outgoing.timeline_end_frame {
        return Err(SpliceError::SpliceFrameOutOfBounds {
            splice_id: splice.splice_id.clone(),
            splice_frame: splice.splice_frame,
            expected_frame: outgoing.timeline_end_frame,
        });
    }
    if splice.crossfade_frames < policy.min_crossfade_frames
        || splice.crossfade_frames > policy.max_crossfade_frames
    {
        return Err(SpliceError::CrossfadeOutOfBounds {
            splice_id: splice.splice_id.clone(),
            frames: splice.crossfade_frames,
            min_frames: policy.min_crossfade_frames,
            max_frames: policy.max_crossfade_frames,
        });
    }
    let half_fade_out = splice.crossfade_frames / 2;
    let half_fade_in = splice.crossfade_frames - half_fade_out;
    if outgoing.tail_handle_frames < half_fade_out {
        return Err(SpliceError::InsufficientHandleFrames {
            splice_id: splice.splice_id.clone(),
            take_id: outgoing.take_id.clone(),
            required: half_fade_out,
            available: outgoing.tail_handle_frames,
        });
    }
    if incoming.head_handle_frames < half_fade_in {
        return Err(SpliceError::InsufficientHandleFrames {
            splice_id: splice.splice_id.clone(),
            take_id: incoming.take_id.clone(),
            required: half_fade_in,
            available: incoming.head_handle_frames,
        });
    }
    if !splice.outgoing_edge_sample.is_finite() || !splice.incoming_edge_sample.is_finite() {
        return Err(SpliceError::NonFiniteSample {
            context: "拼接点边界采样",
        });
    }
    let edge_dc_step = (splice.outgoing_edge_sample - splice.incoming_edge_sample).abs();
    if edge_dc_step > policy.max_dc_step_amplitude {
        return Err(SpliceError::DcStepExceeded {
            splice_id: splice.splice_id.clone(),
            dc_step: edge_dc_step,
            limit: policy.max_dc_step_amplitude,
        });
    }
    let polarity_mismatch = outgoing.polarity_inverted != incoming.polarity_inverted;
    if polarity_mismatch && !policy.allow_phase_polarity_mismatch {
        return Err(SpliceError::PolarityMismatchForbidden {
            splice_id: splice.splice_id.clone(),
            outgoing_take_id: outgoing.take_id.clone(),
            incoming_take_id: incoming.take_id.clone(),
        });
    }
    let (outgoing_zero_crossing, incoming_zero_crossing) = match policy.zero_crossing_mode {
        ZeroCrossingMode::Disabled => (None, None),
        ZeroCrossingMode::NearestWithinWindow => {
            let out_zc = find_nearest_zero_crossing(
                &splice.outgoing_samples,
                splice.window_origin_frame,
                splice.splice_frame,
                policy.zero_crossing_search_window_frames,
                policy.max_zero_crossing_residual,
            )?;
            let in_zc = find_nearest_zero_crossing(
                &splice.incoming_samples,
                splice.window_origin_frame,
                splice.splice_frame,
                policy.zero_crossing_search_window_frames,
                policy.max_zero_crossing_residual,
            )?;
            (out_zc, in_zc)
        }
        ZeroCrossingMode::RequireStrict => {
            let out_zc = find_nearest_zero_crossing(
                &splice.outgoing_samples,
                splice.window_origin_frame,
                splice.splice_frame,
                policy.zero_crossing_search_window_frames,
                policy.max_zero_crossing_residual,
            )?;
            if out_zc.is_none() {
                return Err(SpliceError::ZeroCrossingMissing {
                    splice_id: splice.splice_id.clone(),
                    side: "前段",
                    target_frame: splice.splice_frame,
                    window_frames: policy.zero_crossing_search_window_frames,
                });
            }
            let in_zc = find_nearest_zero_crossing(
                &splice.incoming_samples,
                splice.window_origin_frame,
                splice.splice_frame,
                policy.zero_crossing_search_window_frames,
                policy.max_zero_crossing_residual,
            )?;
            if in_zc.is_none() {
                return Err(SpliceError::ZeroCrossingMissing {
                    splice_id: splice.splice_id.clone(),
                    side: "后段",
                    target_frame: splice.splice_frame,
                    window_frames: policy.zero_crossing_search_window_frames,
                });
            }
            (out_zc, in_zc)
        }
    };
    let adjusted_splice_frame = match (&outgoing_zero_crossing, &incoming_zero_crossing) {
        (Some(o), Some(i)) => {
            if o.offset_from_target.unsigned_abs() <= i.offset_from_target.unsigned_abs() {
                o.frame
            } else {
                i.frame
            }
        }
        (Some(o), None) => o.frame,
        (None, Some(i)) => i.frame,
        (None, None) => splice.splice_frame,
    };
    let (midpoint_fade_out_gain, midpoint_fade_in_gain) = evaluate_curve_gains(splice.curve, 0.5)?;
    Ok(SpliceValidationOutcome {
        splice_id: splice.splice_id.clone(),
        adjusted_splice_frame,
        effective_crossfade_frames: splice.crossfade_frames,
        curve: splice.curve,
        edge_dc_step,
        outgoing_zero_crossing,
        incoming_zero_crossing,
        midpoint_fade_out_gain,
        midpoint_fade_in_gain,
        polarity_warning: polarity_mismatch,
    })
}

pub fn audit_comp_splices(
    policy: &SpliceGuardPolicy,
    takes: &[TakeSlice],
    splices: &[SpliceCandidate],
) -> Result<CompSpliceAuditReport, SpliceError> {
    validate_policy(policy)?;
    let mut take_map: BTreeMap<String, &TakeSlice> = BTreeMap::new();
    let mut covered_lanes: BTreeSet<u32> = BTreeSet::new();
    for take in takes {
        validate_take_slice(take)?;
        if take_map.contains_key(&take.take_id) {
            return Err(SpliceError::DuplicateTakeId {
                take_id: take.take_id.clone(),
            });
        }
        covered_lanes.insert(take.lane_index);
        take_map.insert(take.take_id.clone(), take);
    }
    let mut outcomes: BTreeMap<String, SpliceValidationOutcome> = BTreeMap::new();
    let mut referenced_takes: BTreeSet<String> = BTreeSet::new();
    let mut polarity_mismatch_splices: BTreeSet<String> = BTreeSet::new();
    let mut total_crossfade_frames: u64 = 0;
    let mut max_dc_step: f64 = 0.0;
    for splice in splices {
        if outcomes.contains_key(&splice.splice_id) {
            return Err(SpliceError::DuplicateSpliceId {
                splice_id: splice.splice_id.clone(),
            });
        }
        let outgoing = take_map.get(&splice.outgoing_take_id).ok_or_else(|| {
            SpliceError::UnknownTakeReference {
                splice_id: splice.splice_id.clone(),
                take_id: splice.outgoing_take_id.clone(),
            }
        })?;
        let incoming = take_map.get(&splice.incoming_take_id).ok_or_else(|| {
            SpliceError::UnknownTakeReference {
                splice_id: splice.splice_id.clone(),
                take_id: splice.incoming_take_id.clone(),
            }
        })?;
        let outcome = validate_splice(policy, outgoing, incoming, splice)?;
        referenced_takes.insert(outgoing.take_id.clone());
        referenced_takes.insert(incoming.take_id.clone());
        if outcome.polarity_warning {
            polarity_mismatch_splices.insert(splice.splice_id.clone());
        }
        total_crossfade_frames = total_crossfade_frames
            .checked_add(outcome.effective_crossfade_frames)
            .ok_or(SpliceError::ArithmeticOverflow {
                context: "总交叉淡入淡出帧数累加",
            })?;
        if outcome.edge_dc_step > max_dc_step {
            max_dc_step = outcome.edge_dc_step;
        }
        outcomes.insert(splice.splice_id.clone(), outcome);
    }
    Ok(CompSpliceAuditReport {
        total_takes: takes.len(),
        total_splices: splices.len(),
        outcomes,
        covered_lanes,
        referenced_takes,
        polarity_mismatch_splices,
        total_crossfade_frames,
        max_dc_step,
    })
}

#[cfg(test)]
mod tests;
