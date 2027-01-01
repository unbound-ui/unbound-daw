use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum EnvelopeHysteresisError {
    InvalidSampleRate { value: f64 },
    InvalidTimeMs { label: &'static str, value: f64 },
    InvalidThresholdRange { label: &'static str, value: f64 },
    InvalidThresholdOrder { open: f64, close: f64 },
    InvalidDetectorMix { value: f64 },
    InvalidRmsWindow { value: f64 },
    InvalidMidWeight { value: f64 },
    InvalidDecimationEpsilon { value: f64 },
    InvalidMaxSlewPerSecond { value: f64 },
    InvalidChannelCount { count: usize },
    ChannelCountMismatch { configured: usize, actual: usize },
    NonFiniteSample { value: f64 },
    NonMonotonicTime { prev_sample: u64, next_sample: u64 },
}

impl fmt::Display for EnvelopeHysteresisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率必须为有限正数且位于 1.0 至 768000.0 之间，当前值：{value}"
                )
            }
            Self::InvalidTimeMs { label, value } => {
                write!(f, "{label}时间必须为有限非负数，当前值：{value}")
            }
            Self::InvalidThresholdRange { label, value } => {
                write!(
                    f,
                    "{label}门限必须为有限数且位于 0.0 至 1.0 之间，当前值：{value}"
                )
            }
            Self::InvalidThresholdOrder { open, close } => {
                write!(f, "开启门限（{open}）必须严格大于关闭门限（{close}）")
            }
            Self::InvalidDetectorMix { value } => {
                write!(
                    f,
                    "峰值/RMS 混合权重必须为有限数且位于 0.0 至 1.0 之间，当前值：{value}"
                )
            }
            Self::InvalidRmsWindow { value } => {
                write!(f, "RMS 窗口时长必须为有限正数，当前值：{value}")
            }
            Self::InvalidMidWeight { value } => {
                write!(
                    f,
                    "中侧联动权重必须为有限数且位于 0.0 至 1.0 之间，当前值：{value}"
                )
            }
            Self::InvalidDecimationEpsilon { value } => {
                write!(f, "抽稀容差必须为有限非负数，当前值：{value}")
            }
            Self::InvalidMaxSlewPerSecond { value } => {
                write!(f, "最大斜率限制必须为有限正数，当前值：{value}")
            }
            Self::InvalidChannelCount { count } => {
                write!(f, "通道数量必须大于 0，当前值：{count}")
            }
            Self::ChannelCountMismatch { configured, actual } => {
                write!(
                    f,
                    "输入帧通道数不匹配，配置为 {configured}，实际为 {actual}"
                )
            }
            Self::NonFiniteSample { value } => {
                write!(f, "输入采样值包含非有限数值：{value}")
            }
            Self::NonMonotonicTime {
                prev_sample,
                next_sample,
            } => {
                write!(
                    f,
                    "自动化点采样位置必须单调不减，前值：{prev_sample}，后值：{next_sample}"
                )
            }
        }
    }
}

impl std::error::Error for EnvelopeHysteresisError {}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), EnvelopeHysteresisError> {
    if !sample_rate_hz.is_finite() || !(1.0..=768_000.0).contains(&sample_rate_hz) {
        return Err(EnvelopeHysteresisError::InvalidSampleRate {
            value: sample_rate_hz,
        });
    }
    Ok(())
}

fn validate_unit_value(value: f64, label: &'static str) -> Result<(), EnvelopeHysteresisError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(EnvelopeHysteresisError::InvalidThresholdRange { label, value });
    }
    Ok(())
}

pub fn time_constant_to_coeff(
    time_ms: f64,
    sample_rate_hz: f64,
) -> Result<f64, EnvelopeHysteresisError> {
    validate_sample_rate(sample_rate_hz)?;
    if !time_ms.is_finite() || time_ms < 0.0 {
        return Err(EnvelopeHysteresisError::InvalidTimeMs {
            label: "滤波",
            value: time_ms,
        });
    }
    if time_ms == 0.0 {
        return Ok(0.0);
    }
    let samples = time_ms * 0.001 * sample_rate_hz;
    Ok((-1.0 / samples).exp())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmoothingCoefficients {
    pub attack_coeff: f64,
    pub release_coeff: f64,
    pub sample_rate_hz: f64,
}

impl SmoothingCoefficients {
    pub fn from_ms(
        attack_ms: f64,
        release_ms: f64,
        sample_rate_hz: f64,
    ) -> Result<Self, EnvelopeHysteresisError> {
        validate_sample_rate(sample_rate_hz)?;
        if !attack_ms.is_finite() || attack_ms < 0.0 {
            return Err(EnvelopeHysteresisError::InvalidTimeMs {
                label: "起音",
                value: attack_ms,
            });
        }
        if !release_ms.is_finite() || release_ms < 0.0 {
            return Err(EnvelopeHysteresisError::InvalidTimeMs {
                label: "释放",
                value: release_ms,
            });
        }
        Ok(Self {
            attack_coeff: time_constant_to_coeff(attack_ms, sample_rate_hz)?,
            release_coeff: time_constant_to_coeff(release_ms, sample_rate_hz)?,
            sample_rate_hz,
        })
    }

    pub fn step(&self, current: f64, target: f64) -> f64 {
        let coeff = if target > current {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        coeff * current + (1.0 - coeff) * target
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChannelLinkMode {
    Independent,
    MaxPeak,
    MeanEnergy,
    MidSideWeighted { mid_weight: f64 },
}

impl ChannelLinkMode {
    pub fn validate(&self) -> Result<(), EnvelopeHysteresisError> {
        if let Self::MidSideWeighted { mid_weight } = *self
            && (!mid_weight.is_finite() || !(0.0..=1.0).contains(&mid_weight))
        {
            return Err(EnvelopeHysteresisError::InvalidMidWeight { value: mid_weight });
        }
        Ok(())
    }
}

pub fn link_channels(
    samples: &[f64],
    mode: ChannelLinkMode,
) -> Result<f64, EnvelopeHysteresisError> {
    if samples.is_empty() {
        return Err(EnvelopeHysteresisError::InvalidChannelCount { count: 0 });
    }
    mode.validate()?;
    for &sample in samples {
        if !sample.is_finite() {
            return Err(EnvelopeHysteresisError::NonFiniteSample { value: sample });
        }
    }
    let linked = match mode {
        ChannelLinkMode::Independent => samples[0].abs(),
        ChannelLinkMode::MaxPeak => samples.iter().fold(0.0_f64, |acc, &s| acc.max(s.abs())),
        ChannelLinkMode::MeanEnergy => {
            let sum_sq = samples.iter().fold(0.0_f64, |acc, &s| acc + s * s);
            (sum_sq / samples.len() as f64).sqrt()
        }
        ChannelLinkMode::MidSideWeighted { mid_weight } => {
            if samples.len() == 1 {
                samples[0].abs()
            } else {
                let mid = 0.5 * (samples[0] + samples[1]).abs();
                let side = 0.5 * (samples[0] - samples[1]).abs();
                mid_weight * mid + (1.0 - mid_weight) * side
            }
        }
    };
    Ok(linked)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectorConfig {
    pub peak_weight: f64,
    pub rms_window_ms: f64,
    pub sample_rate_hz: f64,
}

impl DetectorConfig {
    pub fn validate(&self) -> Result<(), EnvelopeHysteresisError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if !self.peak_weight.is_finite() || !(0.0..=1.0).contains(&self.peak_weight) {
            return Err(EnvelopeHysteresisError::InvalidDetectorMix {
                value: self.peak_weight,
            });
        }
        if !self.rms_window_ms.is_finite() || self.rms_window_ms <= 0.0 {
            return Err(EnvelopeHysteresisError::InvalidRmsWindow {
                value: self.rms_window_ms,
            });
        }
        Ok(())
    }

    pub fn rms_coeff(&self) -> Result<f64, EnvelopeHysteresisError> {
        self.validate()?;
        time_constant_to_coeff(self.rms_window_ms, self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HybridDetector {
    config: DetectorConfig,
    rms_coeff: f64,
    rms_sq_state: f64,
}

impl HybridDetector {
    pub fn new(config: DetectorConfig) -> Result<Self, EnvelopeHysteresisError> {
        let rms_coeff = config.rms_coeff()?;
        Ok(Self {
            config,
            rms_coeff,
            rms_sq_state: 0.0,
        })
    }

    pub fn reset(&mut self) {
        self.rms_sq_state = 0.0;
    }

    pub fn process_sample(&mut self, sample: f64) -> Result<f64, EnvelopeHysteresisError> {
        if !sample.is_finite() {
            return Err(EnvelopeHysteresisError::NonFiniteSample { value: sample });
        }
        let peak = sample.abs();
        self.rms_sq_state =
            self.rms_coeff * self.rms_sq_state + (1.0 - self.rms_coeff) * (sample * sample);
        let rms = self.rms_sq_state.max(0.0).sqrt();
        Ok(self.config.peak_weight * peak + (1.0 - self.config.peak_weight) * rms)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HysteresisState {
    Closed,
    Open,
    Holding { remaining_samples: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HysteresisConfig {
    pub open_threshold: f64,
    pub close_threshold: f64,
    pub hold_ms: f64,
    pub sample_rate_hz: f64,
}

impl HysteresisConfig {
    pub fn validate(&self) -> Result<(), EnvelopeHysteresisError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_unit_value(self.open_threshold, "开启")?;
        validate_unit_value(self.close_threshold, "关闭")?;
        if self.open_threshold <= self.close_threshold {
            return Err(EnvelopeHysteresisError::InvalidThresholdOrder {
                open: self.open_threshold,
                close: self.close_threshold,
            });
        }
        if !self.hold_ms.is_finite() || self.hold_ms < 0.0 {
            return Err(EnvelopeHysteresisError::InvalidTimeMs {
                label: "保持",
                value: self.hold_ms,
            });
        }
        Ok(())
    }

    pub fn hold_samples(&self) -> u64 {
        (self.hold_ms * 0.001 * self.sample_rate_hz)
            .round()
            .max(0.0) as u64
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HysteresisGate {
    config: HysteresisConfig,
    state: HysteresisState,
    hold_samples: u64,
}

impl HysteresisGate {
    pub fn new(config: HysteresisConfig) -> Result<Self, EnvelopeHysteresisError> {
        config.validate()?;
        let hold_samples = config.hold_samples();
        Ok(Self {
            config,
            state: HysteresisState::Closed,
            hold_samples,
        })
    }

    pub fn state(&self) -> HysteresisState {
        self.state
    }

    pub fn is_active(&self) -> bool {
        !matches!(self.state, HysteresisState::Closed)
    }

    pub fn reset(&mut self) {
        self.state = HysteresisState::Closed;
    }

    pub fn step(&mut self, level: f64) -> Result<HysteresisState, EnvelopeHysteresisError> {
        if !level.is_finite() {
            return Err(EnvelopeHysteresisError::NonFiniteSample { value: level });
        }
        self.state = match self.state {
            HysteresisState::Closed => {
                if level >= self.config.open_threshold {
                    HysteresisState::Open
                } else {
                    HysteresisState::Closed
                }
            }
            HysteresisState::Open => {
                if level <= self.config.close_threshold {
                    if self.hold_samples == 0 {
                        HysteresisState::Closed
                    } else {
                        HysteresisState::Holding {
                            remaining_samples: self.hold_samples,
                        }
                    }
                } else {
                    HysteresisState::Open
                }
            }
            HysteresisState::Holding { remaining_samples } => {
                if level >= self.config.open_threshold {
                    HysteresisState::Open
                } else if remaining_samples <= 1 {
                    HysteresisState::Closed
                } else {
                    HysteresisState::Holding {
                        remaining_samples: remaining_samples - 1,
                    }
                }
            }
        };
        Ok(self.state)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub sample_index: u64,
    pub value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutputCurveConfig {
    pub decimation_epsilon: f64,
    pub max_slew_per_second: f64,
    pub sample_rate_hz: f64,
}

impl OutputCurveConfig {
    pub fn validate(&self) -> Result<(), EnvelopeHysteresisError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if !self.decimation_epsilon.is_finite() || self.decimation_epsilon < 0.0 {
            return Err(EnvelopeHysteresisError::InvalidDecimationEpsilon {
                value: self.decimation_epsilon,
            });
        }
        if !self.max_slew_per_second.is_finite() || self.max_slew_per_second <= 0.0 {
            return Err(EnvelopeHysteresisError::InvalidMaxSlewPerSecond {
                value: self.max_slew_per_second,
            });
        }
        Ok(())
    }
}

pub fn apply_slew_limit(
    prev: f64,
    target: f64,
    dt_samples: u64,
    max_slew_per_second: f64,
    sample_rate_hz: f64,
) -> Result<f64, EnvelopeHysteresisError> {
    validate_sample_rate(sample_rate_hz)?;
    if !max_slew_per_second.is_finite() || max_slew_per_second <= 0.0 {
        return Err(EnvelopeHysteresisError::InvalidMaxSlewPerSecond {
            value: max_slew_per_second,
        });
    }
    if !prev.is_finite() {
        return Err(EnvelopeHysteresisError::NonFiniteSample { value: prev });
    }
    if !target.is_finite() {
        return Err(EnvelopeHysteresisError::NonFiniteSample { value: target });
    }
    let max_delta = max_slew_per_second * (dt_samples as f64 / sample_rate_hz);
    let delta = target - prev;
    if delta > max_delta {
        Ok(prev + max_delta)
    } else if delta < -max_delta {
        Ok(prev - max_delta)
    } else {
        Ok(target)
    }
}

fn validate_points(points: &[AutomationPoint]) -> Result<(), EnvelopeHysteresisError> {
    for (idx, pt) in points.iter().enumerate() {
        if !pt.value.is_finite() {
            return Err(EnvelopeHysteresisError::NonFiniteSample { value: pt.value });
        }
        if idx > 0 {
            let prev = points[idx - 1].sample_index;
            if pt.sample_index < prev {
                return Err(EnvelopeHysteresisError::NonMonotonicTime {
                    prev_sample: prev,
                    next_sample: pt.sample_index,
                });
            }
        }
    }
    Ok(())
}

pub fn decimate_points(
    points: &[AutomationPoint],
    epsilon: f64,
) -> Result<Vec<AutomationPoint>, EnvelopeHysteresisError> {
    if !epsilon.is_finite() || epsilon < 0.0 {
        return Err(EnvelopeHysteresisError::InvalidDecimationEpsilon { value: epsilon });
    }
    validate_points(points)?;
    if points.len() <= 2 {
        return Ok(points.to_vec());
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut stack = vec![(0_usize, points.len() - 1)];
    while let Some((start, end)) = stack.pop() {
        if end <= start + 1 {
            continue;
        }
        let p_start = points[start];
        let p_end = points[end];
        let span = (p_end.sample_index - p_start.sample_index) as f64;
        let mut max_err = -1.0_f64;
        let mut max_idx = start;
        for (offset, pt) in points.iter().enumerate().take(end).skip(start + 1) {
            let interp = if span == 0.0 {
                p_start.value
            } else {
                let ratio = (pt.sample_index - p_start.sample_index) as f64 / span;
                p_start.value + (p_end.value - p_start.value) * ratio
            };
            let err = (pt.value - interp).abs();
            if err > max_err {
                max_err = err;
                max_idx = offset;
            }
        }
        if max_err > epsilon {
            keep[max_idx] = true;
            stack.push((start, max_idx));
            stack.push((max_idx, end));
        }
    }
    let mut out = Vec::new();
    for (idx, pt) in points.iter().copied().enumerate() {
        if keep[idx] {
            out.push(pt);
        }
    }
    Ok(out)
}

pub fn smooth_and_decimate(
    points: &[AutomationPoint],
    config: &OutputCurveConfig,
) -> Result<Vec<AutomationPoint>, EnvelopeHysteresisError> {
    config.validate()?;
    validate_points(points)?;
    if points.is_empty() {
        return Ok(Vec::new());
    }
    let mut limited = Vec::with_capacity(points.len());
    limited.push(points[0]);
    for idx in 1..points.len() {
        let prev = limited[idx - 1];
        let curr = points[idx];
        let dt = curr.sample_index - prev.sample_index;
        let value = apply_slew_limit(
            prev.value,
            curr.value,
            dt,
            config.max_slew_per_second,
            config.sample_rate_hz,
        )?;
        limited.push(AutomationPoint {
            sample_index: curr.sample_index,
            value,
        });
    }
    decimate_points(&limited, config.decimation_epsilon)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FollowerSpec {
    pub detector: DetectorConfig,
    pub hysteresis: HysteresisConfig,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub output: OutputCurveConfig,
    pub link_mode: ChannelLinkMode,
    pub channel_count: usize,
}

impl FollowerSpec {
    pub fn validate(&self) -> Result<(), EnvelopeHysteresisError> {
        self.detector.validate()?;
        self.hysteresis.validate()?;
        let _ = SmoothingCoefficients::from_ms(
            self.attack_ms,
            self.release_ms,
            self.detector.sample_rate_hz,
        )?;
        self.output.validate()?;
        self.link_mode.validate()?;
        if self.channel_count == 0 {
            return Err(EnvelopeHysteresisError::InvalidChannelCount { count: 0 });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FollowerStepResult {
    pub sample_index: u64,
    pub detected_level: f64,
    pub smoothed_level: f64,
    pub gate_state: HysteresisState,
    pub gate_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeFollowerProcessor {
    spec: FollowerSpec,
    detectors: Vec<HybridDetector>,
    linked_detector: HybridDetector,
    coeffs: SmoothingCoefficients,
    gate: HysteresisGate,
    envelope: f64,
    sample_index: u64,
}

impl EnvelopeFollowerProcessor {
    pub fn new(spec: FollowerSpec) -> Result<Self, EnvelopeHysteresisError> {
        spec.validate()?;
        let mut detectors = Vec::with_capacity(spec.channel_count);
        for _ in 0..spec.channel_count {
            detectors.push(HybridDetector::new(spec.detector)?);
        }
        let linked_detector = HybridDetector::new(spec.detector)?;
        let coeffs = SmoothingCoefficients::from_ms(
            spec.attack_ms,
            spec.release_ms,
            spec.detector.sample_rate_hz,
        )?;
        let gate = HysteresisGate::new(spec.hysteresis)?;
        Ok(Self {
            spec,
            detectors,
            linked_detector,
            coeffs,
            gate,
            envelope: 0.0,
            sample_index: 0,
        })
    }

    pub fn reset(&mut self) {
        for det in &mut self.detectors {
            det.reset();
        }
        self.linked_detector.reset();
        self.gate.reset();
        self.envelope = 0.0;
        self.sample_index = 0;
    }

    pub fn process_frame(
        &mut self,
        frame: &[f64],
    ) -> Result<FollowerStepResult, EnvelopeHysteresisError> {
        if frame.len() != self.spec.channel_count {
            return Err(EnvelopeHysteresisError::ChannelCountMismatch {
                configured: self.spec.channel_count,
                actual: frame.len(),
            });
        }
        let detected = match self.spec.link_mode {
            ChannelLinkMode::Independent => {
                let mut sum = 0.0_f64;
                for (det, &sample) in self.detectors.iter_mut().zip(frame.iter()) {
                    sum += det.process_sample(sample)?;
                }
                sum / self.spec.channel_count as f64
            }
            mode => {
                let linked_sample = link_channels(frame, mode)?;
                self.linked_detector.process_sample(linked_sample)?
            }
        };
        let smoothed = self.coeffs.step(self.envelope, detected);
        self.envelope = smoothed;
        let gate_state = self.gate.step(smoothed)?;
        let gate_active = self.gate.is_active();
        let current_index = self.sample_index;
        self.sample_index += 1;
        Ok(FollowerStepResult {
            sample_index: current_index,
            detected_level: detected,
            smoothed_level: smoothed,
            gate_state,
            gate_active,
        })
    }

    pub fn process_block(
        &mut self,
        frames: &[&[f64]],
    ) -> Result<Vec<AutomationPoint>, EnvelopeHysteresisError> {
        let mut raw_points = Vec::with_capacity(frames.len());
        for frame in frames {
            let step = self.process_frame(frame)?;
            raw_points.push(AutomationPoint {
                sample_index: step.sample_index,
                value: step.smoothed_level,
            });
        }
        smooth_and_decimate(&raw_points, &self.spec.output)
    }
}

#[cfg(test)]
mod tests;
