use std::error::Error;
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI};
use std::fmt;

const MIN_PROGRESS: f64 = 0.0;
const MAX_PROGRESS: f64 = 1.0;
const MIN_LOG_CURVE_DB: f64 = 3.0;
const MAX_LOG_CURVE_DB: f64 = 60.0;
const DEFAULT_LOG_CURVE_DB: f64 = 18.0;
const DEFAULT_SAMPLE_COUNT: usize = 129;
const MIN_SAMPLE_COUNT: usize = 3;
const DEFAULT_AMPLITUDE_TOLERANCE: f64 = 1e-9;
const DEFAULT_POWER_TOLERANCE: f64 = 1e-9;
const MONOTONIC_EPSILON: f64 = 1e-12;
const MIDPOINT_BALANCE_EPSILON: f64 = 1e-9;
const ENDPOINT_EPSILON: f64 = 1e-9;
const MILLIS_PER_SECOND: f64 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossfadeShape {
    Linear,
    EqualPower,
    SCurve,
    Logarithmic,
}

impl CrossfadeShape {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Linear => "线性交叉淡化",
            Self::EqualPower => "等功率交叉淡化",
            Self::SCurve => "余弦 S 曲线交叉淡化",
            Self::Logarithmic => "对数交叉淡化",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossfadeConfig {
    pub shape: CrossfadeShape,
    pub log_curve_db: f64,
    pub sample_count: usize,
    pub amplitude_sum_tolerance: f64,
    pub power_sum_tolerance: f64,
}

impl CrossfadeConfig {
    pub fn new(shape: CrossfadeShape) -> Self {
        Self {
            shape,
            log_curve_db: DEFAULT_LOG_CURVE_DB,
            sample_count: DEFAULT_SAMPLE_COUNT,
            amplitude_sum_tolerance: DEFAULT_AMPLITUDE_TOLERANCE,
            power_sum_tolerance: DEFAULT_POWER_TOLERANCE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrossfadeWindow {
    pub clip_a_start_frame: u64,
    pub clip_a_end_frame: u64,
    pub clip_b_start_frame: u64,
    pub clip_b_end_frame: u64,
    pub sample_rate_hz: u32,
    pub overlap_frames: u64,
    pub max_overlap_frames: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlapSummary {
    pub start_frame: u64,
    pub end_frame: u64,
    pub overlap_frames: u64,
    pub duration_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossfadeGainPair {
    pub progress: f64,
    pub fade_out: f64,
    pub fade_in: f64,
    pub amplitude_sum: f64,
    pub power_sum: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossfadeAuditReport {
    pub shape: CrossfadeShape,
    pub midpoint_fade_out: f64,
    pub midpoint_fade_in: f64,
    pub midpoint_amplitude_sum: f64,
    pub midpoint_power_sum: f64,
    pub max_amplitude_sum_error: f64,
    pub max_power_sum_error: f64,
    pub min_rms_gain: f64,
    pub max_rms_gain: f64,
    pub endpoints_ok: bool,
    pub monotonic_ok: bool,
    pub midpoint_balanced: bool,
    pub amplitude_within_tolerance: bool,
    pub power_within_tolerance: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CrossfadeSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidClipRange {
        label: &'static str,
        start_frame: u64,
        end_frame: u64,
    },
    ClipsDoNotOverlap {
        clip_a_end_frame: u64,
        clip_b_start_frame: u64,
    },
    ClipOrderInvalid {
        clip_a_start_frame: u64,
        clip_b_start_frame: u64,
    },
    InvalidOverlapLength {
        declared_frames: u64,
        actual_frames: u64,
    },
    OverlapExceedsLimit {
        overlap_frames: u64,
        max_overlap_frames: u64,
    },
    FrameOutOfWindow {
        frame: u64,
        start_frame: u64,
        end_frame: u64,
    },
    ProgressOutOfRange {
        progress: f64,
    },
    InvalidLogCurveDb {
        log_curve_db: f64,
    },
    InvalidSampleCount {
        sample_count: usize,
    },
    InvalidTolerance {
        label: &'static str,
        value: f64,
    },
    EnergyConservationFailed {
        shape: CrossfadeShape,
        max_error: f64,
        tolerance: f64,
    },
    MidpointNotBalanced {
        shape: CrossfadeShape,
        fade_out: f64,
        fade_in: f64,
    },
    MonotonicityViolated {
        shape: CrossfadeShape,
    },
    EndpointMismatch {
        shape: CrossfadeShape,
    },
}

impl fmt::Display for CrossfadeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率必须大于 0，当前为 {sample_rate_hz} Hz")
            }
            Self::InvalidClipRange {
                label,
                start_frame,
                end_frame,
            } => write!(
                f,
                "{label}区间非法：起始帧 {start_frame} 必须小于结束帧 {end_frame}"
            ),
            Self::ClipsDoNotOverlap {
                clip_a_end_frame,
                clip_b_start_frame,
            } => write!(
                f,
                "前后片段不存在重叠区间：前片段结束帧 {clip_a_end_frame}，后片段起始帧 {clip_b_start_frame}"
            ),
            Self::ClipOrderInvalid {
                clip_a_start_frame,
                clip_b_start_frame,
            } => write!(
                f,
                "片段顺序非法：后片段起始帧 {clip_b_start_frame} 早于前片段起始帧 {clip_a_start_frame}"
            ),
            Self::InvalidOverlapLength {
                declared_frames,
                actual_frames,
            } => write!(
                f,
                "重叠长度不匹配：声明 {declared_frames} 帧，实际重叠 {actual_frames} 帧"
            ),
            Self::OverlapExceedsLimit {
                overlap_frames,
                max_overlap_frames,
            } => write!(
                f,
                "重叠长度 {overlap_frames} 帧超过允许上限 {max_overlap_frames} 帧"
            ),
            Self::FrameOutOfWindow {
                frame,
                start_frame,
                end_frame,
            } => write!(
                f,
                "采样帧 {frame} 超出交叉淡化窗口 [{start_frame}, {end_frame}]"
            ),
            Self::ProgressOutOfRange { progress } => {
                write!(
                    f,
                    "归一化进度必须为有限值且位于 [0.0, 1.0]，当前为 {progress}"
                )
            }
            Self::InvalidLogCurveDb { log_curve_db } => write!(
                f,
                "对数曲线衰减参数必须为有限值且位于 [{MIN_LOG_CURVE_DB}, {MAX_LOG_CURVE_DB}] dB，当前为 {log_curve_db}"
            ),
            Self::InvalidSampleCount { sample_count } => write!(
                f,
                "校验采样点数必须不少于 {MIN_SAMPLE_COUNT}，当前为 {sample_count}"
            ),
            Self::InvalidTolerance { label, value } => {
                write!(f, "{label}容差必须为有限正数，当前为 {value}")
            }
            Self::EnergyConservationFailed {
                shape,
                max_error,
                tolerance,
            } => write!(
                f,
                "{}守恒校验失败：最大误差 {max_error:.12} 超过容差 {tolerance:.12}",
                shape.display_name()
            ),
            Self::MidpointNotBalanced {
                shape,
                fade_out,
                fade_in,
            } => write!(
                f,
                "{}中点增益不对称：淡出 {fade_out:.12}，淡入 {fade_in:.12}",
                shape.display_name()
            ),
            Self::MonotonicityViolated { shape } => {
                write!(f, "{}违反淡出递减或淡入递增单调性", shape.display_name())
            }
            Self::EndpointMismatch { shape } => {
                write!(
                    f,
                    "{}端点增益不符合 (1, 0) 与 (0, 1) 规范",
                    shape.display_name()
                )
            }
        }
    }
}

impl Error for CrossfadeSpecError {}

pub fn validate_overlap_window(
    window: CrossfadeWindow,
) -> Result<OverlapSummary, CrossfadeSpecError> {
    if window.sample_rate_hz == 0 {
        return Err(CrossfadeSpecError::InvalidSampleRate {
            sample_rate_hz: window.sample_rate_hz,
        });
    }
    if window.clip_a_end_frame <= window.clip_a_start_frame {
        return Err(CrossfadeSpecError::InvalidClipRange {
            label: "前片段",
            start_frame: window.clip_a_start_frame,
            end_frame: window.clip_a_end_frame,
        });
    }
    if window.clip_b_end_frame <= window.clip_b_start_frame {
        return Err(CrossfadeSpecError::InvalidClipRange {
            label: "后片段",
            start_frame: window.clip_b_start_frame,
            end_frame: window.clip_b_end_frame,
        });
    }
    if window.clip_b_start_frame < window.clip_a_start_frame {
        return Err(CrossfadeSpecError::ClipOrderInvalid {
            clip_a_start_frame: window.clip_a_start_frame,
            clip_b_start_frame: window.clip_b_start_frame,
        });
    }
    if window.clip_b_start_frame >= window.clip_a_end_frame {
        return Err(CrossfadeSpecError::ClipsDoNotOverlap {
            clip_a_end_frame: window.clip_a_end_frame,
            clip_b_start_frame: window.clip_b_start_frame,
        });
    }

    let start_frame = window.clip_b_start_frame;
    let end_frame = window.clip_a_end_frame.min(window.clip_b_end_frame);
    let actual_frames = end_frame.saturating_sub(start_frame);

    if window.overlap_frames == 0 || window.overlap_frames != actual_frames {
        return Err(CrossfadeSpecError::InvalidOverlapLength {
            declared_frames: window.overlap_frames,
            actual_frames,
        });
    }
    if window.overlap_frames > window.max_overlap_frames {
        return Err(CrossfadeSpecError::OverlapExceedsLimit {
            overlap_frames: window.overlap_frames,
            max_overlap_frames: window.max_overlap_frames,
        });
    }

    let duration_ms = (actual_frames as f64 / f64::from(window.sample_rate_hz)) * MILLIS_PER_SECOND;
    Ok(OverlapSummary {
        start_frame,
        end_frame,
        overlap_frames: actual_frames,
        duration_ms,
    })
}

fn validate_config(config: &CrossfadeConfig) -> Result<(), CrossfadeSpecError> {
    if !config.log_curve_db.is_finite()
        || config.log_curve_db < MIN_LOG_CURVE_DB
        || config.log_curve_db > MAX_LOG_CURVE_DB
    {
        return Err(CrossfadeSpecError::InvalidLogCurveDb {
            log_curve_db: config.log_curve_db,
        });
    }
    if config.sample_count < MIN_SAMPLE_COUNT {
        return Err(CrossfadeSpecError::InvalidSampleCount {
            sample_count: config.sample_count,
        });
    }
    if !config.amplitude_sum_tolerance.is_finite() || config.amplitude_sum_tolerance <= 0.0 {
        return Err(CrossfadeSpecError::InvalidTolerance {
            label: "幅度之和",
            value: config.amplitude_sum_tolerance,
        });
    }
    if !config.power_sum_tolerance.is_finite() || config.power_sum_tolerance <= 0.0 {
        return Err(CrossfadeSpecError::InvalidTolerance {
            label: "功率平方和",
            value: config.power_sum_tolerance,
        });
    }
    Ok(())
}

pub fn evaluate_gains(
    shape: CrossfadeShape,
    progress: f64,
    log_curve_db: f64,
) -> Result<CrossfadeGainPair, CrossfadeSpecError> {
    if !progress.is_finite() || !(MIN_PROGRESS..=MAX_PROGRESS).contains(&progress) {
        return Err(CrossfadeSpecError::ProgressOutOfRange { progress });
    }
    if !log_curve_db.is_finite()
        || log_curve_db < MIN_LOG_CURVE_DB
        || log_curve_db > MAX_LOG_CURVE_DB
    {
        return Err(CrossfadeSpecError::InvalidLogCurveDb { log_curve_db });
    }

    let (fade_out, fade_in) = match shape {
        CrossfadeShape::Linear => (1.0 - progress, progress),
        CrossfadeShape::EqualPower => {
            let angle = progress * FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        CrossfadeShape::SCurve => {
            let fade_in = 0.5 - 0.5 * (progress * PI).cos();
            let fade_out = 1.0 - fade_in;
            (fade_out, fade_in)
        }
        CrossfadeShape::Logarithmic => {
            let alpha = (10.0_f64.powf(log_curve_db / 20.0) - 1.0).max(0.01);
            let denom = (1.0 + alpha).ln();
            let fade_in = (1.0 + alpha * progress).ln() / denom;
            let fade_out = (1.0 + alpha * (1.0 - progress)).ln() / denom;
            (fade_out, fade_in)
        }
    };

    let amplitude_sum = fade_out + fade_in;
    let power_sum = fade_out * fade_out + fade_in * fade_in;

    Ok(CrossfadeGainPair {
        progress,
        fade_out,
        fade_in,
        amplitude_sum,
        power_sum,
    })
}

pub fn evaluate_at_frame(
    window: CrossfadeWindow,
    frame: u64,
    config: &CrossfadeConfig,
) -> Result<CrossfadeGainPair, CrossfadeSpecError> {
    let summary = validate_overlap_window(window)?;
    validate_config(config)?;
    if frame < summary.start_frame || frame > summary.end_frame {
        return Err(CrossfadeSpecError::FrameOutOfWindow {
            frame,
            start_frame: summary.start_frame,
            end_frame: summary.end_frame,
        });
    }
    let progress = frame.saturating_sub(summary.start_frame) as f64 / summary.overlap_frames as f64;
    evaluate_gains(config.shape, progress, config.log_curve_db)
}

pub fn audit_crossfade_spec(
    config: &CrossfadeConfig,
) -> Result<CrossfadeAuditReport, CrossfadeSpecError> {
    validate_config(config)?;

    let start = evaluate_gains(config.shape, 0.0, config.log_curve_db)?;
    let mid = evaluate_gains(config.shape, 0.5, config.log_curve_db)?;
    let end = evaluate_gains(config.shape, 1.0, config.log_curve_db)?;

    let endpoints_ok = (start.fade_out - 1.0).abs() <= ENDPOINT_EPSILON
        && start.fade_in.abs() <= ENDPOINT_EPSILON
        && end.fade_out.abs() <= ENDPOINT_EPSILON
        && (end.fade_in - 1.0).abs() <= ENDPOINT_EPSILON;

    let midpoint_balanced = (mid.fade_out - mid.fade_in).abs() <= MIDPOINT_BALANCE_EPSILON;

    let mut max_amplitude_sum_error = 0.0_f64;
    let mut max_power_sum_error = 0.0_f64;
    let mut min_rms_gain = f64::INFINITY;
    let mut max_rms_gain = 0.0_f64;
    let mut prev_out = start.fade_out;
    let mut prev_in = start.fade_in;
    let mut monotonic_ok = true;

    let last_index = (config.sample_count - 1) as f64;
    for index in 0..config.sample_count {
        let progress = index as f64 / last_index;
        let pair = evaluate_gains(config.shape, progress, config.log_curve_db)?;
        if index > 0
            && (pair.fade_out > prev_out + MONOTONIC_EPSILON
                || pair.fade_in + MONOTONIC_EPSILON < prev_in)
        {
            monotonic_ok = false;
        }
        prev_out = pair.fade_out;
        prev_in = pair.fade_in;

        let amp_err = (pair.amplitude_sum - 1.0).abs();
        let pow_err = (pair.power_sum - 1.0).abs();
        let rms = pair.power_sum.sqrt();

        max_amplitude_sum_error = max_amplitude_sum_error.max(amp_err);
        max_power_sum_error = max_power_sum_error.max(pow_err);
        min_rms_gain = min_rms_gain.min(rms);
        max_rms_gain = max_rms_gain.max(rms);
    }

    Ok(CrossfadeAuditReport {
        shape: config.shape,
        midpoint_fade_out: mid.fade_out,
        midpoint_fade_in: mid.fade_in,
        midpoint_amplitude_sum: mid.amplitude_sum,
        midpoint_power_sum: mid.power_sum,
        max_amplitude_sum_error,
        max_power_sum_error,
        min_rms_gain,
        max_rms_gain,
        endpoints_ok,
        monotonic_ok,
        midpoint_balanced,
        amplitude_within_tolerance: max_amplitude_sum_error <= config.amplitude_sum_tolerance,
        power_within_tolerance: max_power_sum_error <= config.power_sum_tolerance,
    })
}

pub fn verify_crossfade_energy(
    config: &CrossfadeConfig,
) -> Result<CrossfadeAuditReport, CrossfadeSpecError> {
    let report = audit_crossfade_spec(config)?;
    if !report.endpoints_ok {
        return Err(CrossfadeSpecError::EndpointMismatch {
            shape: config.shape,
        });
    }
    if !report.monotonic_ok {
        return Err(CrossfadeSpecError::MonotonicityViolated {
            shape: config.shape,
        });
    }
    if !report.midpoint_balanced {
        return Err(CrossfadeSpecError::MidpointNotBalanced {
            shape: config.shape,
            fade_out: report.midpoint_fade_out,
            fade_in: report.midpoint_fade_in,
        });
    }
    match config.shape {
        CrossfadeShape::Linear | CrossfadeShape::SCurve => {
            if !report.amplitude_within_tolerance {
                return Err(CrossfadeSpecError::EnergyConservationFailed {
                    shape: config.shape,
                    max_error: report.max_amplitude_sum_error,
                    tolerance: config.amplitude_sum_tolerance,
                });
            }
        }
        CrossfadeShape::EqualPower => {
            if !report.power_within_tolerance {
                return Err(CrossfadeSpecError::EnergyConservationFailed {
                    shape: config.shape,
                    max_error: report.max_power_sum_error,
                    tolerance: config.power_sum_tolerance,
                });
            }
        }
        CrossfadeShape::Logarithmic => {}
    }
    Ok(report)
}

pub fn equal_power_midpoint_target() -> f64 {
    FRAC_1_SQRT_2
}

#[cfg(test)]
mod tests;
