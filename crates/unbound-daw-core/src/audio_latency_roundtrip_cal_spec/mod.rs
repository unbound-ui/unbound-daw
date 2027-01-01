use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 16_384;
const MIN_PULSE_AMPLITUDE: f64 = 0.05;
const MAX_PULSE_AMPLITUDE: f64 = 1.0;
const MIN_PULSE_WIDTH_FRAMES: usize = 1;
const MAX_PULSE_WIDTH_FRAMES: usize = 64;
const MAX_DRIVER_REPORTED_FRAMES: u32 = 262_144;
const MAX_HARDWARE_OFFSET_FRAMES: i64 = 1_048_576;
const EPSILON: f64 = 1e-12;
const AMBIGUOUS_POLARITY_RATIO: f64 = 0.85;

#[derive(Debug, Clone, PartialEq)]
pub enum RtlCalError {
    InvalidSampleRate {
        value: u32,
    },
    InvalidBufferSize {
        value: u32,
    },
    InvalidBufferCount {
        value: u32,
    },
    InvalidPulseAmplitude {
        value: f64,
    },
    InvalidPulseWidth {
        value: usize,
    },
    InvalidThreshold {
        value: f64,
    },
    InvalidConfidenceThreshold {
        value: f64,
    },
    InvalidDriverReportedFrames {
        value: u32,
    },
    InvalidDriftTolerance {
        value: f64,
    },
    InvalidWindowBounds {
        start: usize,
        end: usize,
        len: usize,
    },
    InvalidMilliseconds {
        value: f64,
    },
    EmptyCapture,
    EmptyPulseTemplate,
    NonFiniteSample {
        index: usize,
    },
    CaptureTooShort {
        actual: usize,
        required: usize,
    },
    PulseNotDetected {
        peak: f64,
        threshold: f64,
    },
    LowConfidence {
        score: f64,
        required: f64,
    },
    InsufficientMeasurements,
    InvalidOffsetRange {
        offset: i64,
    },
    ArithmeticOverflow,
    InvalidRecordFormat {
        line: usize,
    },
    MissingRecordField {
        field: &'static str,
    },
    InvalidRecordField {
        field: &'static str,
    },
}

impl fmt::Display for RtlCalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率超出允许范围（8000 至 768000 赫兹）：{value}")
            }
            Self::InvalidBufferSize { value } => {
                write!(f, "缓冲区帧数超出允许范围（16 至 16384）：{value}")
            }
            Self::InvalidBufferCount { value } => {
                write!(f, "驱动缓冲区数量必须大于等于 1：{value}")
            }
            Self::InvalidPulseAmplitude { value } => {
                write!(f, "脉冲幅度无效，必须在 0.05 至 1.0 之间：{value}")
            }
            Self::InvalidPulseWidth { value } => {
                write!(f, "脉冲宽度帧数超出允许范围（1 至 64）：{value}")
            }
            Self::InvalidThreshold { value } => {
                write!(f, "检测阈值无效，必须为大于 0 且小于 1 的有限数值：{value}")
            }
            Self::InvalidConfidenceThreshold { value } => {
                write!(f, "置信度阈值无效，必须在 0.0 至 1.0 之间：{value}")
            }
            Self::InvalidDriverReportedFrames { value } => {
                write!(f, "驱动上报延迟帧数超出允许范围（最大 262144）：{value}")
            }
            Self::InvalidDriftTolerance { value } => {
                write!(f, "抖动容差帧数必须为非负有限数值：{value}")
            }
            Self::InvalidWindowBounds { start, end, len } => {
                write!(f, "搜索窗口越界：起始 {start}，结束 {end}，信号长度 {len}")
            }
            Self::InvalidMilliseconds { value } => {
                write!(f, "毫秒数值必须为非负有限数值：{value}")
            }
            Self::EmptyCapture => write!(f, "环回采集信号不能为空"),
            Self::EmptyPulseTemplate => write!(f, "参考脉冲序列不能为空"),
            Self::NonFiniteSample { index } => {
                write!(f, "采集信号在第 {index} 帧包含非有限数值")
            }
            Self::CaptureTooShort { actual, required } => {
                write!(
                    f,
                    "采集信号长度不足：当前 {actual} 帧，至少需要 {required} 帧"
                )
            }
            Self::PulseNotDetected { peak, threshold } => {
                write!(
                    f,
                    "未检测到有效环回脉冲：峰值 {peak:.4} 低于阈值 {threshold:.4}"
                )
            }
            Self::LowConfidence { score, required } => {
                write!(
                    f,
                    "环回校准置信度不足：当前 {score:.4}，最低要求 {required:.4}"
                )
            }
            Self::InsufficientMeasurements => write!(f, "至少需要一次有效往返延迟测量结果"),
            Self::InvalidOffsetRange { offset } => {
                write!(f, "硬件补偿偏移帧数超出允许范围：{offset}")
            }
            Self::ArithmeticOverflow => write!(f, "时间轴补偿计算发生整数溢出"),
            Self::InvalidRecordFormat { line } => {
                write!(f, "校准记录第 {line} 行格式无效")
            }
            Self::MissingRecordField { field } => {
                write!(f, "校准记录缺少必要字段：{field}")
            }
            Self::InvalidRecordField { field } => {
                write!(f, "校准记录字段数值无效：{field}")
            }
        }
    }
}

impl Error for RtlCalError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PolarityState {
    Normal,
    Inverted,
    Ambiguous,
}

impl PolarityState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "正相",
            Self::Inverted => "反相",
            Self::Ambiguous => "不确定",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Inverted => "inverted",
            Self::Ambiguous => "ambiguous",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, RtlCalError> {
        match code {
            "normal" => Ok(Self::Normal),
            "inverted" => Ok(Self::Inverted),
            "ambiguous" => Ok(Self::Ambiguous),
            _ => Err(RtlCalError::InvalidRecordField {
                field: "极性状态"
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationStatus {
    Passed,
    PolarityInverted,
    PolarityAmbiguous,
    LowConfidence,
    DriftExceeded,
}

impl CalibrationStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Passed => "校准通过",
            Self::PolarityInverted => "检测到反相",
            Self::PolarityAmbiguous => "极性不确定",
            Self::LowConfidence => "置信度不足",
            Self::DriftExceeded => "抖动超出容差",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::PolarityInverted => "polarity_inverted",
            Self::PolarityAmbiguous => "polarity_ambiguous",
            Self::LowConfidence => "low_confidence",
            Self::DriftExceeded => "drift_exceeded",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, RtlCalError> {
        match code {
            "passed" => Ok(Self::Passed),
            "polarity_inverted" => Ok(Self::PolarityInverted),
            "polarity_ambiguous" => Ok(Self::PolarityAmbiguous),
            "low_confidence" => Ok(Self::LowConfidence),
            "drift_exceeded" => Ok(Self::DriftExceeded),
            _ => Err(RtlCalError::InvalidRecordField {
                field: "校准状态"
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PulseKind {
    Impulse,
    BipolarDoublet,
    ChirpBurst,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopbackCalConfig {
    pub sample_rate_hz: u32,
    pub buffer_size_frames: u32,
    pub driver_buffer_count: u32,
    pub driver_reported_rtl_frames: u32,
    pub pulse_kind: PulseKind,
    pub pulse_amplitude: f64,
    pub pulse_width_frames: usize,
    pub detection_threshold: f64,
    pub min_confidence: f64,
    pub max_jitter_frames: f64,
    pub search_window_start: usize,
    pub search_window_end: Option<usize>,
}

impl LoopbackCalConfig {
    pub fn default_for(sample_rate_hz: u32, buffer_size_frames: u32) -> Result<Self, RtlCalError> {
        let cfg = Self {
            sample_rate_hz,
            buffer_size_frames,
            driver_buffer_count: 2,
            driver_reported_rtl_frames: buffer_size_frames.saturating_mul(2),
            pulse_kind: PulseKind::Impulse,
            pulse_amplitude: 0.75,
            pulse_width_frames: 1,
            detection_threshold: 0.25,
            min_confidence: 0.6,
            max_jitter_frames: 1.5,
            search_window_start: 0,
            search_window_end: None,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), RtlCalError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(RtlCalError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !(MIN_BUFFER_FRAMES..=MAX_BUFFER_FRAMES).contains(&self.buffer_size_frames) {
            return Err(RtlCalError::InvalidBufferSize {
                value: self.buffer_size_frames,
            });
        }
        if self.driver_buffer_count == 0 {
            return Err(RtlCalError::InvalidBufferCount {
                value: self.driver_buffer_count,
            });
        }
        if self.driver_reported_rtl_frames > MAX_DRIVER_REPORTED_FRAMES {
            return Err(RtlCalError::InvalidDriverReportedFrames {
                value: self.driver_reported_rtl_frames,
            });
        }
        if !self.pulse_amplitude.is_finite()
            || !(MIN_PULSE_AMPLITUDE..=MAX_PULSE_AMPLITUDE).contains(&self.pulse_amplitude)
        {
            return Err(RtlCalError::InvalidPulseAmplitude {
                value: self.pulse_amplitude,
            });
        }
        if !(MIN_PULSE_WIDTH_FRAMES..=MAX_PULSE_WIDTH_FRAMES).contains(&self.pulse_width_frames) {
            return Err(RtlCalError::InvalidPulseWidth {
                value: self.pulse_width_frames,
            });
        }
        if !self.detection_threshold.is_finite()
            || self.detection_threshold <= 0.0
            || self.detection_threshold >= 1.0
        {
            return Err(RtlCalError::InvalidThreshold {
                value: self.detection_threshold,
            });
        }
        if !self.min_confidence.is_finite() || !(0.0..=1.0).contains(&self.min_confidence) {
            return Err(RtlCalError::InvalidConfidenceThreshold {
                value: self.min_confidence,
            });
        }
        if !self.max_jitter_frames.is_finite() || self.max_jitter_frames < 0.0 {
            return Err(RtlCalError::InvalidDriftTolerance {
                value: self.max_jitter_frames,
            });
        }
        if let Some(end) = self.search_window_end
            && end <= self.search_window_start
        {
            return Err(RtlCalError::InvalidWindowBounds {
                start: self.search_window_start,
                end,
                len: 0,
            });
        }
        Ok(())
    }

    pub fn frames_to_ms(&self, frames: f64) -> f64 {
        (frames * 1_000.0) / f64::from(self.sample_rate_hz)
    }

    pub fn ms_to_frames(&self, ms: f64) -> Result<f64, RtlCalError> {
        self.validate()?;
        if !ms.is_finite() || ms < 0.0 {
            return Err(RtlCalError::InvalidMilliseconds { value: ms });
        }
        Ok((ms * f64::from(self.sample_rate_hz)) / 1_000.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PulseDetection {
    pub integer_lag_frames: usize,
    pub fractional_lag_frames: f64,
    pub peak_signed_correlation: f64,
    pub peak_abs_correlation: f64,
    pub noise_floor_rms: f64,
    pub snr_db: f64,
    pub polarity: PolarityState,
    pub confidence: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationRunSummary {
    pub sample_count: usize,
    pub median_rtl_frames: f64,
    pub mean_rtl_frames: f64,
    pub min_rtl_frames: f64,
    pub max_rtl_frames: f64,
    pub jitter_span_frames: f64,
    pub median_rtl_ms: f64,
    pub driver_reported_rtl_frames: u32,
    pub hardware_offset_frames: i64,
    pub hardware_offset_ms: f64,
    pub polarity: PolarityState,
    pub mean_confidence: f64,
    pub status: CalibrationStatus,
}

pub fn build_probe_pulse(
    config: &LoopbackCalConfig,
    total_frames: usize,
) -> Result<Vec<f64>, RtlCalError> {
    config.validate()?;
    let width = config.pulse_width_frames;
    if total_frames < width {
        return Err(RtlCalError::CaptureTooShort {
            actual: total_frames,
            required: width,
        });
    }
    let mut signal = vec![0.0_f64; total_frames];
    match config.pulse_kind {
        PulseKind::Impulse => {
            for sample in signal.iter_mut().take(width) {
                *sample = config.pulse_amplitude;
            }
        }
        PulseKind::BipolarDoublet => {
            let effective = width.max(2);
            if total_frames < effective {
                return Err(RtlCalError::CaptureTooShort {
                    actual: total_frames,
                    required: effective,
                });
            }
            let half = effective / 2;
            for sample in signal.iter_mut().take(half) {
                *sample = config.pulse_amplitude;
            }
            for sample in signal.iter_mut().take(effective).skip(half) {
                *sample = -config.pulse_amplitude;
            }
        }
        PulseKind::ChirpBurst => {
            let effective = width.max(4);
            if total_frames < effective {
                return Err(RtlCalError::CaptureTooShort {
                    actual: total_frames,
                    required: effective,
                });
            }
            let denom = (effective - 1) as f64;
            for (idx, sample) in signal.iter_mut().take(effective).enumerate() {
                let t = idx as f64 / denom;
                let phase = std::f64::consts::TAU * (1.0 + 3.0 * t) * t;
                let window = 0.5 - 0.5 * (std::f64::consts::TAU * t).cos();
                *sample = config.pulse_amplitude * window * phase.sin();
            }
        }
    }
    Ok(signal)
}

fn validate_signal_slice(samples: &[f64]) -> Result<(), RtlCalError> {
    for (index, &value) in samples.iter().enumerate() {
        if !value.is_finite() {
            return Err(RtlCalError::NonFiniteSample { index });
        }
    }
    Ok(())
}

fn normalized_correlation_at(reference: &[f64], capture: &[f64], lag: usize, ref_norm: f64) -> f64 {
    let mut dot = 0.0_f64;
    let mut cap_energy = 0.0_f64;
    for (offset, &r) in reference.iter().enumerate() {
        let c = capture[lag + offset];
        dot += r * c;
        cap_energy += c * c;
    }
    let denom = ref_norm * cap_energy.sqrt();
    if denom <= EPSILON {
        0.0
    } else {
        (dot / denom).clamp(-1.0, 1.0)
    }
}

pub fn detect_loopback_pulse(
    config: &LoopbackCalConfig,
    reference_pulse: &[f64],
    capture: &[f64],
) -> Result<PulseDetection, RtlCalError> {
    config.validate()?;
    if reference_pulse.is_empty() {
        return Err(RtlCalError::EmptyPulseTemplate);
    }
    if capture.is_empty() {
        return Err(RtlCalError::EmptyCapture);
    }
    validate_signal_slice(reference_pulse)?;
    validate_signal_slice(capture)?;

    let ref_len = reference_pulse.len();
    if capture.len() < ref_len {
        return Err(RtlCalError::CaptureTooShort {
            actual: capture.len(),
            required: ref_len,
        });
    }

    let max_valid_lag = capture.len() - ref_len;
    let start = config.search_window_start;
    let end = match config.search_window_end {
        Some(value) => value,
        None => max_valid_lag + 1,
    };
    if start > max_valid_lag || end > max_valid_lag + 1 || start >= end {
        return Err(RtlCalError::InvalidWindowBounds {
            start,
            end,
            len: capture.len(),
        });
    }

    let ref_energy: f64 = reference_pulse.iter().map(|v| v * v).sum();
    let ref_norm = ref_energy.sqrt();
    if ref_norm <= EPSILON {
        return Err(RtlCalError::EmptyPulseTemplate);
    }

    let mut best_lag = start;
    let mut best_signed = 0.0_f64;
    let mut best_abs = 0.0_f64;
    let mut best_pos = 0.0_f64;
    let mut best_neg = 0.0_f64;

    let mut correlations = Vec::with_capacity(end - start);
    for lag in start..end {
        let corr = normalized_correlation_at(reference_pulse, capture, lag, ref_norm);
        correlations.push(corr);
        if corr > best_pos {
            best_pos = corr;
        }
        if corr < best_neg {
            best_neg = corr;
        }
        let abs_corr = corr.abs();
        if abs_corr > best_abs {
            best_abs = abs_corr;
            best_signed = corr;
            best_lag = lag;
        }
    }

    if best_abs < config.detection_threshold {
        return Err(RtlCalError::PulseNotDetected {
            peak: best_abs,
            threshold: config.detection_threshold,
        });
    }

    let local_idx = best_lag - start;
    let frac_offset = if local_idx > 0 && local_idx + 1 < correlations.len() {
        let left = correlations[local_idx - 1].abs();
        let center = correlations[local_idx].abs();
        let right = correlations[local_idx + 1].abs();
        let denom = left - 2.0 * center + right;
        if denom.abs() > EPSILON {
            (0.5 * (left - right) / denom).clamp(-0.5, 0.5)
        } else {
            0.0
        }
    } else {
        0.0
    };
    let fractional_lag = (best_lag as f64 + frac_offset).max(0.0);

    let polarity = if best_pos >= config.detection_threshold
        && (-best_neg) >= config.detection_threshold
        && (best_pos.min(-best_neg) / best_pos.max(-best_neg)) >= AMBIGUOUS_POLARITY_RATIO
    {
        PolarityState::Ambiguous
    } else if best_signed >= 0.0 {
        PolarityState::Normal
    } else {
        PolarityState::Inverted
    };

    let guard = ref_len.max(4);
    let mut noise_sq_sum = 0.0_f64;
    let mut noise_count = 0_usize;
    let mut peak_sample_abs = 0.0_f64;
    for (idx, &sample) in capture.iter().enumerate() {
        let dist = idx.abs_diff(best_lag);
        if dist < guard {
            let a = sample.abs();
            if a > peak_sample_abs {
                peak_sample_abs = a;
            }
        } else {
            noise_sq_sum += sample * sample;
            noise_count += 1;
        }
    }
    let noise_floor_rms = if noise_count > 0 {
        (noise_sq_sum / noise_count as f64).sqrt()
    } else {
        0.0
    };
    let snr_db = if noise_floor_rms <= EPSILON {
        96.0
    } else {
        (20.0 * (peak_sample_abs.max(EPSILON) / noise_floor_rms).log10()).clamp(0.0, 96.0)
    };
    let snr_factor = (snr_db / 40.0).clamp(0.0, 1.0);
    let confidence = (0.65 * best_abs + 0.35 * snr_factor).clamp(0.0, 1.0);

    Ok(PulseDetection {
        integer_lag_frames: best_lag,
        fractional_lag_frames: fractional_lag,
        peak_signed_correlation: best_signed,
        peak_abs_correlation: best_abs,
        noise_floor_rms,
        snr_db,
        polarity,
        confidence,
    })
}

pub fn summarize_calibration_runs(
    config: &LoopbackCalConfig,
    detections: &[PulseDetection],
) -> Result<CalibrationRunSummary, RtlCalError> {
    config.validate()?;
    if detections.is_empty() {
        return Err(RtlCalError::InsufficientMeasurements);
    }

    let mut lags = Vec::with_capacity(detections.len());
    let mut sum_lags = 0.0_f64;
    let mut sum_conf = 0.0_f64;
    let mut normal_count = 0_usize;
    let mut inverted_count = 0_usize;
    let mut ambiguous_count = 0_usize;

    for det in detections {
        if !det.fractional_lag_frames.is_finite() || det.fractional_lag_frames < 0.0 {
            return Err(RtlCalError::InvalidRecordField {
                field: "延迟帧数"
            });
        }
        lags.push(det.fractional_lag_frames);
        sum_lags += det.fractional_lag_frames;
        sum_conf += det.confidence.clamp(0.0, 1.0);
        match det.polarity {
            PolarityState::Normal => normal_count += 1,
            PolarityState::Inverted => inverted_count += 1,
            PolarityState::Ambiguous => ambiguous_count += 1,
        }
    }

    lags.sort_by(|a, b| a.total_cmp(b));
    let count = lags.len();
    let mid = count / 2;
    let median_rtl_frames = if count % 2 == 1 {
        lags[mid]
    } else {
        0.5 * (lags[mid - 1] + lags[mid])
    };
    let min_rtl_frames = lags[0];
    let max_rtl_frames = lags[count - 1];
    let mean_rtl_frames = sum_lags / count as f64;
    let jitter_span_frames = max_rtl_frames - min_rtl_frames;
    let mean_confidence = sum_conf / count as f64;

    let measured_rounded = median_rtl_frames.round() as i64;
    let reported = i64::from(config.driver_reported_rtl_frames);
    let hardware_offset_frames = measured_rounded
        .checked_sub(reported)
        .ok_or(RtlCalError::ArithmeticOverflow)?;
    if hardware_offset_frames.abs() > MAX_HARDWARE_OFFSET_FRAMES {
        return Err(RtlCalError::InvalidOffsetRange {
            offset: hardware_offset_frames,
        });
    }

    let polarity = if ambiguous_count > 0
        || (normal_count > 0 && inverted_count > 0 && normal_count == inverted_count)
    {
        PolarityState::Ambiguous
    } else if inverted_count > normal_count {
        PolarityState::Inverted
    } else {
        PolarityState::Normal
    };

    let status = match polarity {
        PolarityState::Inverted => CalibrationStatus::PolarityInverted,
        PolarityState::Ambiguous => CalibrationStatus::PolarityAmbiguous,
        PolarityState::Normal => {
            if mean_confidence < config.min_confidence {
                CalibrationStatus::LowConfidence
            } else if jitter_span_frames > config.max_jitter_frames {
                CalibrationStatus::DriftExceeded
            } else {
                CalibrationStatus::Passed
            }
        }
    };

    Ok(CalibrationRunSummary {
        sample_count: count,
        median_rtl_frames,
        mean_rtl_frames,
        min_rtl_frames,
        max_rtl_frames,
        jitter_span_frames,
        median_rtl_ms: config.frames_to_ms(median_rtl_frames),
        driver_reported_rtl_frames: config.driver_reported_rtl_frames,
        hardware_offset_frames,
        hardware_offset_ms: config.frames_to_ms(hardware_offset_frames as f64),
        polarity,
        mean_confidence,
        status,
    })
}

pub fn apply_hardware_offset(
    recorded_position_frames: i64,
    offset_frames: i64,
) -> Result<i64, RtlCalError> {
    if offset_frames.abs() > MAX_HARDWARE_OFFSET_FRAMES {
        return Err(RtlCalError::InvalidOffsetRange {
            offset: offset_frames,
        });
    }
    recorded_position_frames
        .checked_sub(offset_frames)
        .ok_or(RtlCalError::ArithmeticOverflow)
}

pub fn format_calibration_report(summary: &CalibrationRunSummary) -> String {
    format!(
        "往返延迟校准报告：状态={}，样本数={}，中位延迟={:.2}帧（{:.3}毫秒），驱动上报={}帧，补偿偏移={}帧（{:.3}毫秒），极性={}，抖动范围={:.2}帧，平均置信度={:.2}",
        summary.status.label(),
        summary.sample_count,
        summary.median_rtl_frames,
        summary.median_rtl_ms,
        summary.driver_reported_rtl_frames,
        summary.hardware_offset_frames,
        summary.hardware_offset_ms,
        summary.polarity.label(),
        summary.jitter_span_frames,
        summary.mean_confidence,
    )
}

pub fn encode_summary_kv(summary: &CalibrationRunSummary) -> String {
    format!(
        "sample_count={}\nmedian_rtl_frames={:.6}\nmean_rtl_frames={:.6}\nmin_rtl_frames={:.6}\nmax_rtl_frames={:.6}\njitter_span_frames={:.6}\nmedian_rtl_ms={:.6}\ndriver_reported_rtl_frames={}\nhardware_offset_frames={}\nhardware_offset_ms={:.6}\npolarity={}\nmean_confidence={:.6}\nstatus={}\n",
        summary.sample_count,
        summary.median_rtl_frames,
        summary.mean_rtl_frames,
        summary.min_rtl_frames,
        summary.max_rtl_frames,
        summary.jitter_span_frames,
        summary.median_rtl_ms,
        summary.driver_reported_rtl_frames,
        summary.hardware_offset_frames,
        summary.hardware_offset_ms,
        summary.polarity.code(),
        summary.mean_confidence,
        summary.status.code(),
    )
}

fn find_kv<'a>(pairs: &[(&'a str, &'a str)], key: &'static str) -> Result<&'a str, RtlCalError> {
    pairs
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .ok_or(RtlCalError::MissingRecordField { field: key })
}

fn parse_f64_field(pairs: &[(&str, &str)], key: &'static str) -> Result<f64, RtlCalError> {
    let raw = find_kv(pairs, key)?;
    let parsed = raw
        .parse::<f64>()
        .map_err(|_| RtlCalError::InvalidRecordField { field: key })?;
    if !parsed.is_finite() {
        return Err(RtlCalError::InvalidRecordField { field: key });
    }
    Ok(parsed)
}

pub fn decode_summary_kv(raw: &str) -> Result<CalibrationRunSummary, RtlCalError> {
    let mut pairs = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            return Err(RtlCalError::InvalidRecordFormat { line: idx + 1 });
        };
        pairs.push((k.trim(), v.trim()));
    }
    let sample_count = find_kv(&pairs, "sample_count")?
        .parse::<usize>()
        .map_err(|_| RtlCalError::InvalidRecordField {
            field: "sample_count",
        })?;
    let driver_reported_rtl_frames = find_kv(&pairs, "driver_reported_rtl_frames")?
        .parse::<u32>()
        .map_err(|_| RtlCalError::InvalidRecordField {
            field: "driver_reported_rtl_frames",
        })?;
    let hardware_offset_frames = find_kv(&pairs, "hardware_offset_frames")?
        .parse::<i64>()
        .map_err(|_| RtlCalError::InvalidRecordField {
            field: "hardware_offset_frames",
        })?;
    if hardware_offset_frames.abs() > MAX_HARDWARE_OFFSET_FRAMES {
        return Err(RtlCalError::InvalidOffsetRange {
            offset: hardware_offset_frames,
        });
    }
    let polarity = PolarityState::from_code(find_kv(&pairs, "polarity")?)?;
    let status = CalibrationStatus::from_code(find_kv(&pairs, "status")?)?;

    Ok(CalibrationRunSummary {
        sample_count,
        median_rtl_frames: parse_f64_field(&pairs, "median_rtl_frames")?,
        mean_rtl_frames: parse_f64_field(&pairs, "mean_rtl_frames")?,
        min_rtl_frames: parse_f64_field(&pairs, "min_rtl_frames")?,
        max_rtl_frames: parse_f64_field(&pairs, "max_rtl_frames")?,
        jitter_span_frames: parse_f64_field(&pairs, "jitter_span_frames")?,
        median_rtl_ms: parse_f64_field(&pairs, "median_rtl_ms")?,
        driver_reported_rtl_frames,
        hardware_offset_frames,
        hardware_offset_ms: parse_f64_field(&pairs, "hardware_offset_ms")?,
        polarity,
        mean_confidence: parse_f64_field(&pairs, "mean_confidence")?,
        status,
    })
}

#[cfg(test)]
mod tests;
