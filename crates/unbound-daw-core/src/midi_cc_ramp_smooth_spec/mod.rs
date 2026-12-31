use std::error::Error;
use std::fmt;

const CANONICAL_PPQ: u64 = 960;
const MAX_PPQ: u32 = 9_600;
const MIDI1_MAX_CC_VALUE: u16 = 127;
const MIDI14_MAX_CC_VALUE: u16 = 16_383;
const MAX_CURVATURE: f64 = 8.0;
const MIN_CURVATURE: f64 = -8.0;
const FIXED_LUT_POINTS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CcResolution {
    SevenBit,
    FourteenBit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CcRampCurveKind {
    Linear,
    StepHold,
    Exponential { curvature: f64 },
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CcControlPoint {
    pub tick: u64,
    pub value: u16,
    pub curve: CcRampCurveKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcStreamHeader {
    pub channel: u8,
    pub controller: u8,
    pub resolution: CcResolution,
    pub ppq: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcResampleConfig {
    pub ppq: u32,
    pub resolution: CcResolution,
    pub step_ticks: u64,
    pub max_points: usize,
    pub merge_duplicates: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CcSmoothingConfig {
    pub sample_rate_hz: u32,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub max_slew_per_step: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CcThinningConfig {
    pub epsilon: f64,
    pub keep_endpoints: bool,
    pub max_output_points: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CcResampledPoint {
    pub tick: u64,
    pub value_norm: f64,
    pub value_quantized: u16,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CcResampledStats {
    pub source_count: usize,
    pub output_count: usize,
    pub min_norm: f64,
    pub max_norm: f64,
    pub max_delta_norm: f64,
    pub monotonic_segments: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CcResampledCurve {
    pub points: Vec<CcResampledPoint>,
    pub stats: CcResampledStats,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CcRampSmoothError {
    InvalidPpq {
        actual: u32,
    },
    EmptySourcePoints,
    NonMonotonicTick {
        index: usize,
        previous_tick: u64,
        current_tick: u64,
    },
    ValueOutOfRange {
        index: usize,
        value: u16,
        max_value: u16,
    },
    InvalidStepTicks {
        step_ticks: u64,
    },
    InvalidMaxPoints {
        max_points: usize,
    },
    OutputLimitExceeded {
        required: usize,
        max_points: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBpmMilli {
        bpm_milli: u64,
    },
    InvalidSmoothingTime {
        time_ms: f64,
    },
    InvalidSlewLimit {
        max_slew_per_step: f64,
    },
    InvalidCurveCurvature {
        curvature: f64,
    },
    InvalidDeadband {
        deadband: f64,
    },
    InvalidControllerNumber {
        controller: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    LegacyTickOverflow {
        raw_tick: i64,
        source_ppq: u32,
    },
}

impl fmt::Display for CcRampSmoothError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { actual } => {
                write!(
                    f,
                    "无效的时间分辨率 PPQ：{actual}（允许范围 1..={MAX_PPQ}）"
                )
            }
            Self::EmptySourcePoints => write!(f, "CC 源控制点序列不能为空"),
            Self::NonMonotonicTick {
                index,
                previous_tick,
                current_tick,
            } => write!(
                f,
                "第 {index} 个 CC 控制点时间戳未按升序排列：前值 {previous_tick}，当前值 {current_tick}"
            ),
            Self::ValueOutOfRange {
                index,
                value,
                max_value,
            } => write!(
                f,
                "第 {index} 个 CC 控制点数值越界：{value}（允许范围 0..={max_value}）"
            ),
            Self::InvalidStepTicks { step_ticks } => {
                write!(f, "重采样步长必须大于 0，当前值：{step_ticks}")
            }
            Self::InvalidMaxPoints { max_points } => {
                write!(f, "重采样输出点数上限无效：{max_points}（至少为 2）")
            }
            Self::OutputLimitExceeded {
                required,
                max_points,
            } => write!(f, "输出点数 {required} 超过允许上限 {max_points}"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率必须大于 0，当前值：{sample_rate_hz}")
            }
            Self::InvalidBpmMilli { bpm_milli } => {
                write!(
                    f,
                    "速度参数无效：{bpm_milli} mBPM（允许范围 20000..=400000）"
                )
            }
            Self::InvalidSmoothingTime { time_ms } => {
                write!(f, "平滑时间参数无效：{time_ms} 毫秒（必须为有限非负数）")
            }
            Self::InvalidSlewLimit { max_slew_per_step } => {
                write!(
                    f,
                    "单步斜率限制无效：{max_slew_per_step}（必须为有限非负数）"
                )
            }
            Self::InvalidCurveCurvature { curvature } => {
                write!(
                    f,
                    "曲线曲率无效：{curvature}（必须为有限值且位于 {MIN_CURVATURE}..={MAX_CURVATURE}）"
                )
            }
            Self::InvalidDeadband { deadband } => {
                write!(f, "抽稀误差阈值无效：{deadband}（必须为有限非负数）")
            }
            Self::InvalidControllerNumber { controller } => {
                write!(
                    f,
                    "MIDI CC 控制器编号越界：{controller}（有效范围 0..=127）"
                )
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道编号越界：{channel}（有效范围 0..=15）")
            }
            Self::LegacyTickOverflow {
                raw_tick,
                source_ppq,
            } => write!(
                f,
                "历史时间戳 {raw_tick}（PPQ={source_ppq}）换算至 960 PPQ 时溢出"
            ),
        }
    }
}

impl Error for CcRampSmoothError {}

pub fn canonical_ppq() -> u64 {
    CANONICAL_PPQ
}

pub fn max_value_for_resolution(resolution: CcResolution) -> u16 {
    match resolution {
        CcResolution::SevenBit => MIDI1_MAX_CC_VALUE,
        CcResolution::FourteenBit => MIDI14_MAX_CC_VALUE,
    }
}

pub fn normalize_legacy_cc_tick(raw_tick: i64, source_ppq: u32) -> Result<i64, CcRampSmoothError> {
    if source_ppq == 0 || source_ppq > MAX_PPQ {
        return Err(CcRampSmoothError::InvalidPpq { actual: source_ppq });
    }
    let numerator = i128::from(raw_tick) * i128::from(CANONICAL_PPQ);
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| CcRampSmoothError::LegacyTickOverflow {
        raw_tick,
        source_ppq,
    })
}

pub fn validate_stream_header(header: &CcStreamHeader) -> Result<(), CcRampSmoothError> {
    if header.channel > 15 {
        return Err(CcRampSmoothError::InvalidChannel {
            channel: header.channel,
        });
    }
    if header.controller > 127 {
        return Err(CcRampSmoothError::InvalidControllerNumber {
            controller: header.controller,
        });
    }
    if header.ppq == 0 || header.ppq > MAX_PPQ {
        return Err(CcRampSmoothError::InvalidPpq { actual: header.ppq });
    }
    Ok(())
}

fn validate_curve_kind(curve: CcRampCurveKind) -> Result<(), CcRampSmoothError> {
    if let CcRampCurveKind::Exponential { curvature } = curve
        && (!curvature.is_finite() || !(MIN_CURVATURE..=MAX_CURVATURE).contains(&curvature))
    {
        return Err(CcRampSmoothError::InvalidCurveCurvature { curvature });
    }
    Ok(())
}

pub fn validate_control_points(
    points: &[CcControlPoint],
    resolution: CcResolution,
    merge_duplicates: bool,
) -> Result<Vec<CcControlPoint>, CcRampSmoothError> {
    if points.is_empty() {
        return Err(CcRampSmoothError::EmptySourcePoints);
    }
    let max_value = max_value_for_resolution(resolution);
    let mut normalized: Vec<CcControlPoint> = Vec::with_capacity(points.len());
    for (index, point) in points.iter().enumerate() {
        if point.value > max_value {
            return Err(CcRampSmoothError::ValueOutOfRange {
                index,
                value: point.value,
                max_value,
            });
        }
        validate_curve_kind(point.curve)?;
        if let Some(last) = normalized.last_mut() {
            if point.tick < last.tick {
                return Err(CcRampSmoothError::NonMonotonicTick {
                    index,
                    previous_tick: last.tick,
                    current_tick: point.tick,
                });
            }
            if point.tick == last.tick {
                if merge_duplicates {
                    *last = *point;
                } else {
                    return Err(CcRampSmoothError::NonMonotonicTick {
                        index,
                        previous_tick: last.tick,
                        current_tick: point.tick,
                    });
                }
                continue;
            }
        }
        normalized.push(*point);
    }
    Ok(normalized)
}

pub fn evaluate_curve_segment(
    t: f64,
    start_value: f64,
    end_value: f64,
    curve: CcRampCurveKind,
) -> Result<f64, CcRampSmoothError> {
    validate_curve_kind(curve)?;
    let clamped_t = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let shaped = match curve {
        CcRampCurveKind::Linear => clamped_t,
        CcRampCurveKind::StepHold => {
            if clamped_t >= 1.0 {
                1.0
            } else {
                0.0
            }
        }
        CcRampCurveKind::Exponential { curvature } => {
            if curvature.abs() < 1e-6 {
                clamped_t
            } else {
                let denom = curvature.exp() - 1.0;
                ((curvature * clamped_t).exp() - 1.0) / denom
            }
        }
        CcRampCurveKind::SCurve => clamped_t * clamped_t * (3.0 - 2.0 * clamped_t),
    };
    Ok(start_value + (end_value - start_value) * shaped)
}

fn quantize_norm(value_norm: f64, resolution: CcResolution) -> u16 {
    let max_value = f64::from(max_value_for_resolution(resolution));
    let clamped = value_norm.clamp(0.0, 1.0);
    let rounded = (clamped * max_value).round();
    if rounded <= 0.0 {
        0
    } else if rounded >= max_value {
        max_value_for_resolution(resolution)
    } else {
        rounded as u16
    }
}

fn compute_stats(source_count: usize, points: &[CcResampledPoint]) -> CcResampledStats {
    let mut min_norm = f64::INFINITY;
    let mut max_norm = f64::NEG_INFINITY;
    let mut max_delta_norm = 0.0_f64;
    let mut monotonic_segments = 0_usize;
    let mut prev_dir = 0_i8;
    for (idx, pt) in points.iter().enumerate() {
        if pt.value_norm < min_norm {
            min_norm = pt.value_norm;
        }
        if pt.value_norm > max_norm {
            max_norm = pt.value_norm;
        }
        if idx > 0 {
            let delta = pt.value_norm - points[idx - 1].value_norm;
            let abs_delta = delta.abs();
            if abs_delta > max_delta_norm {
                max_delta_norm = abs_delta;
            }
            let dir = if delta > 1e-12 {
                1_i8
            } else if delta < -1e-12 {
                -1_i8
            } else {
                0_i8
            };
            if dir != 0 && dir != prev_dir {
                monotonic_segments += 1;
                prev_dir = dir;
            }
        }
    }
    if points.is_empty() {
        min_norm = 0.0;
        max_norm = 0.0;
    }
    CcResampledStats {
        source_count,
        output_count: points.len(),
        min_norm,
        max_norm,
        max_delta_norm,
        monotonic_segments,
    }
}

fn evaluate_sorted_points_norm(
    sorted: &[CcControlPoint],
    tick: u64,
    resolution: CcResolution,
) -> Result<f64, CcRampSmoothError> {
    let max_value = f64::from(max_value_for_resolution(resolution));
    if tick <= sorted[0].tick {
        return Ok(f64::from(sorted[0].value) / max_value);
    }
    let last_idx = sorted.len() - 1;
    if tick >= sorted[last_idx].tick {
        return Ok(f64::from(sorted[last_idx].value) / max_value);
    }
    let right_idx = sorted.partition_point(|pt| pt.tick <= tick);
    let left = sorted[right_idx - 1];
    let right = sorted[right_idx];
    let span = right.tick.saturating_sub(left.tick);
    if span == 0 {
        return Ok(f64::from(right.value) / max_value);
    }
    let t = (tick - left.tick) as f64 / span as f64;
    let start_norm = f64::from(left.value) / max_value;
    let end_norm = f64::from(right.value) / max_value;
    evaluate_curve_segment(t, start_norm, end_norm, left.curve)
}

pub fn sample_cc_value_at_tick(
    points: &[CcControlPoint],
    tick: u64,
    resolution: CcResolution,
) -> Result<u16, CcRampSmoothError> {
    let sorted = validate_control_points(points, resolution, true)?;
    let norm = evaluate_sorted_points_norm(&sorted, tick, resolution)?;
    Ok(quantize_norm(norm, resolution))
}

pub fn resample_cc_curve(
    points: &[CcControlPoint],
    config: &CcResampleConfig,
) -> Result<CcResampledCurve, CcRampSmoothError> {
    if config.ppq == 0 || config.ppq > MAX_PPQ {
        return Err(CcRampSmoothError::InvalidPpq { actual: config.ppq });
    }
    if config.step_ticks == 0 {
        return Err(CcRampSmoothError::InvalidStepTicks {
            step_ticks: config.step_ticks,
        });
    }
    if config.max_points < 2 {
        return Err(CcRampSmoothError::InvalidMaxPoints {
            max_points: config.max_points,
        });
    }
    let sorted = validate_control_points(points, config.resolution, config.merge_duplicates)?;
    let start_tick = sorted[0].tick;
    let end_tick = sorted[sorted.len() - 1].tick;
    if start_tick == end_tick {
        let norm =
            f64::from(sorted[0].value) / f64::from(max_value_for_resolution(config.resolution));
        let single = CcResampledPoint {
            tick: start_tick,
            value_norm: norm,
            value_quantized: sorted[0].value,
        };
        let stats = compute_stats(sorted.len(), &[single]);
        return Ok(CcResampledCurve {
            points: vec![single],
            stats,
        });
    }

    let span = end_tick - start_tick;
    let full_steps = span / config.step_ticks;
    let has_tail = (span % config.step_ticks) != 0;
    let required_u128 = u128::from(full_steps) + 1_u128 + if has_tail { 1_u128 } else { 0_u128 };
    let required =
        usize::try_from(required_u128).map_err(|_| CcRampSmoothError::OutputLimitExceeded {
            required: usize::MAX,
            max_points: config.max_points,
        })?;
    if required > config.max_points {
        return Err(CcRampSmoothError::OutputLimitExceeded {
            required,
            max_points: config.max_points,
        });
    }

    let mut output: Vec<CcResampledPoint> = Vec::with_capacity(required);
    let mut step_index: u64 = 0;
    loop {
        let offset = step_index.saturating_mul(config.step_ticks);
        if offset >= span {
            break;
        }
        let tick = start_tick + offset;
        let value_norm = evaluate_sorted_points_norm(&sorted, tick, config.resolution)?;
        output.push(CcResampledPoint {
            tick,
            value_norm,
            value_quantized: quantize_norm(value_norm, config.resolution),
        });
        step_index += 1;
    }

    let end_norm = evaluate_sorted_points_norm(&sorted, end_tick, config.resolution)?;
    output.push(CcResampledPoint {
        tick: end_tick,
        value_norm: end_norm,
        value_quantized: quantize_norm(end_norm, config.resolution),
    });

    let stats = compute_stats(sorted.len(), &output);
    Ok(CcResampledCurve {
        points: output,
        stats,
    })
}

fn ticks_to_ms(step_ticks: u64, bpm_milli: u64, ppq: u32) -> f64 {
    let numerator = u128::from(step_ticks) * 60_000_000_u128;
    let denom = u128::from(bpm_milli) * u128::from(ppq);
    (numerator as f64) / (denom as f64)
}

pub fn smooth_cc_curve_one_pole(
    curve: &CcResampledCurve,
    step_ticks: u64,
    bpm_milli: u64,
    ppq: u32,
    config: &CcSmoothingConfig,
    resolution: CcResolution,
) -> Result<CcResampledCurve, CcRampSmoothError> {
    if curve.points.is_empty() {
        return Err(CcRampSmoothError::EmptySourcePoints);
    }
    if step_ticks == 0 {
        return Err(CcRampSmoothError::InvalidStepTicks { step_ticks });
    }
    if !(20_000..=400_000).contains(&bpm_milli) {
        return Err(CcRampSmoothError::InvalidBpmMilli { bpm_milli });
    }
    if ppq == 0 || ppq > MAX_PPQ {
        return Err(CcRampSmoothError::InvalidPpq { actual: ppq });
    }
    if config.sample_rate_hz == 0 {
        return Err(CcRampSmoothError::InvalidSampleRate {
            sample_rate_hz: config.sample_rate_hz,
        });
    }
    if !config.attack_ms.is_finite() || config.attack_ms < 0.0 {
        return Err(CcRampSmoothError::InvalidSmoothingTime {
            time_ms: config.attack_ms,
        });
    }
    if !config.release_ms.is_finite() || config.release_ms < 0.0 {
        return Err(CcRampSmoothError::InvalidSmoothingTime {
            time_ms: config.release_ms,
        });
    }
    if let Some(limit) = config.max_slew_per_step
        && (!limit.is_finite() || limit < 0.0)
    {
        return Err(CcRampSmoothError::InvalidSlewLimit {
            max_slew_per_step: limit,
        });
    }

    let dt_ms = ticks_to_ms(step_ticks, bpm_milli, ppq);
    let mut output: Vec<CcResampledPoint> = Vec::with_capacity(curve.points.len());
    let mut prev_val = curve.points[0].value_norm.clamp(0.0, 1.0);
    output.push(CcResampledPoint {
        tick: curve.points[0].tick,
        value_norm: prev_val,
        value_quantized: quantize_norm(prev_val, resolution),
    });

    for pt in curve.points.iter().skip(1) {
        let target = pt.value_norm.clamp(0.0, 1.0);
        let tau_ms = if target >= prev_val {
            config.attack_ms
        } else {
            config.release_ms
        };
        let mut next_val = if tau_ms <= 0.0 {
            target
        } else {
            let coeff = 1.0 - (-dt_ms / tau_ms).exp();
            prev_val + (target - prev_val) * coeff
        };
        if let Some(max_slew) = config.max_slew_per_step {
            let delta = next_val - prev_val;
            if delta.abs() > max_slew {
                next_val = prev_val + max_slew.copysign(delta);
            }
        }
        next_val = next_val.clamp(0.0, 1.0);
        output.push(CcResampledPoint {
            tick: pt.tick,
            value_norm: next_val,
            value_quantized: quantize_norm(next_val, resolution),
        });
        prev_val = next_val;
    }

    let stats = compute_stats(curve.stats.source_count, &output);
    Ok(CcResampledCurve {
        points: output,
        stats,
    })
}

pub fn thin_cc_curve(
    points: &[CcResampledPoint],
    config: &CcThinningConfig,
) -> Result<Vec<CcResampledPoint>, CcRampSmoothError> {
    if !config.epsilon.is_finite() || config.epsilon < 0.0 {
        return Err(CcRampSmoothError::InvalidDeadband {
            deadband: config.epsilon,
        });
    }
    if points.len() <= 2 {
        let result = points.to_vec();
        if let Some(max_out) = config.max_output_points
            && result.len() > max_out
        {
            return Err(CcRampSmoothError::OutputLimitExceeded {
                required: result.len(),
                max_points: max_out,
            });
        }
        return Ok(result);
    }

    let mut kept: Vec<CcResampledPoint> = Vec::with_capacity(points.len());
    kept.push(points[0]);
    let mut anchor_idx = 0_usize;
    for candidate_idx in 1..(points.len() - 1) {
        let anchor = points[anchor_idx];
        let end = points[candidate_idx + 1];
        let span = end.tick.saturating_sub(anchor.tick);
        let interp = if span == 0 {
            anchor.value_norm
        } else {
            let ratio = points[candidate_idx].tick.saturating_sub(anchor.tick) as f64 / span as f64;
            anchor.value_norm + (end.value_norm - anchor.value_norm) * ratio
        };
        let err = (points[candidate_idx].value_norm - interp).abs();
        if err > config.epsilon {
            kept.push(points[candidate_idx]);
            anchor_idx = candidate_idx;
        }
    }

    if config.keep_endpoints {
        kept.push(points[points.len() - 1]);
    } else if let Some(last) = points.last()
        && let Some(prev) = kept.last()
        && (last.value_norm - prev.value_norm).abs() > config.epsilon
    {
        kept.push(*last);
    }

    if let Some(max_out) = config.max_output_points
        && kept.len() > max_out
    {
        return Err(CcRampSmoothError::OutputLimitExceeded {
            required: kept.len(),
            max_points: max_out,
        });
    }
    Ok(kept)
}

pub fn compile_fixed_cc_lut(
    points: &[CcControlPoint],
    resolution: CcResolution,
) -> Result<[f32; FIXED_LUT_POINTS], CcRampSmoothError> {
    let sorted = validate_control_points(points, resolution, true)?;
    let start_tick = sorted[0].tick;
    let end_tick = sorted[sorted.len() - 1].tick;
    let span = end_tick.saturating_sub(start_tick);
    let mut lut = [0.0_f32; FIXED_LUT_POINTS];
    for (idx, slot) in lut.iter_mut().enumerate() {
        let tick = if span == 0 {
            start_tick
        } else {
            let scaled = (u128::from(span) * idx as u128 + ((FIXED_LUT_POINTS - 1) as u128 / 2))
                / (FIXED_LUT_POINTS - 1) as u128;
            start_tick + scaled as u64
        };
        let norm = evaluate_sorted_points_norm(&sorted, tick, resolution)?;
        *slot = norm.clamp(0.0, 1.0) as f32;
    }
    Ok(lut)
}

pub fn sample_fixed_cc_lut(lut: &[f32; FIXED_LUT_POINTS], time_norm: f32) -> f32 {
    if !time_norm.is_finite() {
        return lut[0];
    }
    let clamped = time_norm.clamp(0.0, 1.0);
    let scaled = clamped * ((FIXED_LUT_POINTS - 1) as f32);
    let base_idx = scaled as usize;
    let next_idx = (base_idx + 1).min(FIXED_LUT_POINTS - 1);
    let frac = scaled - (base_idx as f32);
    let a = lut[base_idx];
    let b = lut[next_idx];
    a + (b - a) * frac
}

#[cfg(test)]
mod tests;
