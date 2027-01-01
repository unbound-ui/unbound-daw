use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 2_000.0;
const MIN_HOLD_MS: f64 = 0.0;
const MAX_HOLD_MS: f64 = 5_000.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 10_000.0;
const MIN_RMS_WINDOW_MS: f64 = 1.0;
const MAX_RMS_WINDOW_MS: f64 = 500.0;
const MIN_DEAD_ZONE: f64 = 0.0;
const MAX_DEAD_ZONE: f64 = 0.95;
const MIN_HYSTERESIS: f64 = 0.0;
const MAX_HYSTERESIS: f64 = 0.5;
const MIN_RANGE_SPAN: f64 = 1.0e-6;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvelopeBallisticsError {
    InvalidSampleRate,
    InvalidAttackMs,
    InvalidHoldMs,
    InvalidReleaseMs,
    InvalidRmsWindowMs,
    InvalidRmsPeakWeight,
    InvalidDeadZoneThreshold,
    InvalidHysteresisWidth,
    InvalidRangeBounds,
    InvalidSignalSample,
    EmptySignalBlock,
    InvalidModeWeightPairing,
}

impl EnvelopeBallisticsError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是有限数值且位于 8000 Hz 至 384000 Hz 范围内",
            Self::InvalidAttackMs => "攻击时间常数必须是有限数值且位于 0.05 ms 至 2000 ms 范围内",
            Self::InvalidHoldMs => "保持时间必须是有限数值且位于 0 ms 至 5000 ms 范围内",
            Self::InvalidReleaseMs => "释放时间常数必须是有限数值且位于 1 ms 至 10000 ms 范围内",
            Self::InvalidRmsWindowMs => "RMS 窗长必须是有限数值且位于 1 ms 至 500 ms 范围内",
            Self::InvalidRmsPeakWeight => {
                "RMS 与峰值检测权重必须是有限数值且位于 0.0 至 1.0 范围内"
            }
            Self::InvalidDeadZoneThreshold => "死区阈值必须是有限数值且位于 0.0 至 0.95 范围内",
            Self::InvalidHysteresisWidth => "迟滞宽度必须是有限数值且满足死区阈值校验约束",
            Self::InvalidRangeBounds => "输出范围边界必须是有限数值且下限必须严格小于上限",
            Self::InvalidSignalSample => "输入采样点必须是有限数值",
            Self::EmptySignalBlock => "输入采样块不能为空",
            Self::InvalidModeWeightPairing => "检测模式与 RMS 权重配置不一致",
        }
    }
}

impl fmt::Display for EnvelopeBallisticsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for EnvelopeBallisticsError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectionMode {
    Peak,
    Rms,
    Hybrid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputPolarity {
    Normal,
    Inverted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputRangeMode {
    Unipolar,
    Bipolar,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnvelopeBallisticsSpec {
    pub sample_rate_hz: f64,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub rms_window_ms: f64,
    pub rms_weight: f64,
    pub detection_mode: DetectionMode,
    pub polarity: OutputPolarity,
    pub dead_zone_threshold: f64,
    pub hysteresis_width: f64,
    pub output_range: OutputRangeMode,
    pub output_min: f64,
    pub output_max: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BallisticsCoefficients {
    pub attack_coeff: f64,
    pub release_coeff: f64,
    pub rms_coeff: f64,
    pub hold_samples: u64,
    pub effective_rms_weight: f64,
    pub effective_peak_weight: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeTracePoint {
    pub index: usize,
    pub detected_level: f64,
    pub envelope_raw: f64,
    pub gate_active: bool,
    pub mapped_output: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeAuditSummary {
    pub peak_detected: f64,
    pub min_output: f64,
    pub max_output: f64,
    pub active_samples: usize,
    pub hold_samples_used: u64,
    pub digest_fnv1a64: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeFollowerState {
    pub rms_sq: f64,
    pub envelope: f64,
    pub hold_remaining: u64,
    pub gate_active: bool,
    pub processed_samples: u64,
}

impl Default for EnvelopeFollowerState {
    fn default() -> Self {
        Self::new()
    }
}

impl EnvelopeFollowerState {
    pub fn new() -> Self {
        Self {
            rms_sq: 0.0,
            envelope: 0.0,
            hold_remaining: 0,
            gate_active: false,
            processed_samples: 0,
        }
    }

    pub fn reset(&mut self) {
        self.rms_sq = 0.0;
        self.envelope = 0.0;
        self.hold_remaining = 0;
        self.gate_active = false;
        self.processed_samples = 0;
    }

    pub fn process_sample(
        &mut self,
        spec: &EnvelopeBallisticsSpec,
        coeffs: &BallisticsCoefficients,
        sample: f64,
    ) -> Result<EnvelopeTracePoint, EnvelopeBallisticsError> {
        if !sample.is_finite() {
            return Err(EnvelopeBallisticsError::InvalidSignalSample);
        }
        let abs_level = sample.abs();
        let sq_level = abs_level * abs_level;
        self.rms_sq = coeffs.rms_coeff * self.rms_sq + (1.0 - coeffs.rms_coeff) * sq_level;
        let rms_level = self.rms_sq.max(0.0).sqrt();
        let detected_level =
            coeffs.effective_rms_weight * rms_level + coeffs.effective_peak_weight * abs_level;

        if detected_level > self.envelope {
            self.envelope =
                coeffs.attack_coeff * self.envelope + (1.0 - coeffs.attack_coeff) * detected_level;
            self.hold_remaining = coeffs.hold_samples;
        } else if self.hold_remaining > 0 {
            self.hold_remaining = self.hold_remaining.saturating_sub(1);
        } else {
            self.envelope = coeffs.release_coeff * self.envelope
                + (1.0 - coeffs.release_coeff) * detected_level;
        }

        let open_threshold = spec.dead_zone_threshold;
        let close_threshold = (spec.dead_zone_threshold - spec.hysteresis_width).max(0.0);
        if self.gate_active {
            if self.envelope <= close_threshold {
                self.gate_active = false;
            }
        } else if self.envelope >= open_threshold && self.envelope > 0.0 {
            self.gate_active = true;
        }

        let mapped_output = spec.map_output(self.envelope, self.gate_active)?;
        let index = match usize::try_from(self.processed_samples) {
            Ok(v) => v,
            Err(_) => usize::MAX,
        };
        self.processed_samples = self.processed_samples.saturating_add(1);

        Ok(EnvelopeTracePoint {
            index,
            detected_level,
            envelope_raw: self.envelope,
            gate_active: self.gate_active,
            mapped_output,
        })
    }
}

impl EnvelopeBallisticsSpec {
    pub fn default_for_sample_rate(sample_rate_hz: f64) -> Result<Self, EnvelopeBallisticsError> {
        let spec = Self {
            sample_rate_hz,
            attack_ms: 5.0,
            hold_ms: 20.0,
            release_ms: 120.0,
            rms_window_ms: 15.0,
            rms_weight: 0.5,
            detection_mode: DetectionMode::Hybrid,
            polarity: OutputPolarity::Normal,
            dead_zone_threshold: 0.02,
            hysteresis_width: 0.005,
            output_range: OutputRangeMode::Unipolar,
            output_min: 0.0,
            output_max: 1.0,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), EnvelopeBallisticsError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(EnvelopeBallisticsError::InvalidSampleRate);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(EnvelopeBallisticsError::InvalidAttackMs);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS {
            return Err(EnvelopeBallisticsError::InvalidHoldMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(EnvelopeBallisticsError::InvalidReleaseMs);
        }
        if !self.rms_window_ms.is_finite()
            || self.rms_window_ms < MIN_RMS_WINDOW_MS
            || self.rms_window_ms > MAX_RMS_WINDOW_MS
        {
            return Err(EnvelopeBallisticsError::InvalidRmsWindowMs);
        }
        if !self.rms_weight.is_finite() || self.rms_weight < 0.0 || self.rms_weight > 1.0 {
            return Err(EnvelopeBallisticsError::InvalidRmsPeakWeight);
        }
        match self.detection_mode {
            DetectionMode::Peak => {
                if self.rms_weight > 0.0 {
                    return Err(EnvelopeBallisticsError::InvalidModeWeightPairing);
                }
            }
            DetectionMode::Rms => {
                if (self.rms_weight - 1.0).abs() > 1.0e-12 {
                    return Err(EnvelopeBallisticsError::InvalidModeWeightPairing);
                }
            }
            DetectionMode::Hybrid => {}
        }
        if !self.dead_zone_threshold.is_finite()
            || self.dead_zone_threshold < MIN_DEAD_ZONE
            || self.dead_zone_threshold > MAX_DEAD_ZONE
        {
            return Err(EnvelopeBallisticsError::InvalidDeadZoneThreshold);
        }
        if !self.hysteresis_width.is_finite()
            || self.hysteresis_width < MIN_HYSTERESIS
            || self.hysteresis_width > MAX_HYSTERESIS
            || self.hysteresis_width > self.dead_zone_threshold
        {
            return Err(EnvelopeBallisticsError::InvalidHysteresisWidth);
        }
        if !self.output_min.is_finite()
            || !self.output_max.is_finite()
            || self.output_max - self.output_min < MIN_RANGE_SPAN
        {
            return Err(EnvelopeBallisticsError::InvalidRangeBounds);
        }
        Ok(())
    }

    pub fn compile_coefficients(&self) -> Result<BallisticsCoefficients, EnvelopeBallisticsError> {
        self.validate()?;
        let attack_coeff = time_ms_to_pole_coeff(self.attack_ms, self.sample_rate_hz);
        let release_coeff = time_ms_to_pole_coeff(self.release_ms, self.sample_rate_hz);
        let rms_coeff = time_ms_to_pole_coeff(self.rms_window_ms, self.sample_rate_hz);
        let hold_samples_f = (self.hold_ms * 0.001 * self.sample_rate_hz)
            .round()
            .max(0.0);
        let hold_samples = hold_samples_f as u64;
        let (effective_rms_weight, effective_peak_weight) = match self.detection_mode {
            DetectionMode::Peak => (0.0, 1.0),
            DetectionMode::Rms => (1.0, 0.0),
            DetectionMode::Hybrid => (self.rms_weight, 1.0 - self.rms_weight),
        };
        Ok(BallisticsCoefficients {
            attack_coeff,
            release_coeff,
            rms_coeff,
            hold_samples,
            effective_rms_weight,
            effective_peak_weight,
        })
    }

    pub fn map_output(
        &self,
        raw_envelope: f64,
        gate_active: bool,
    ) -> Result<f64, EnvelopeBallisticsError> {
        self.validate()?;
        if !raw_envelope.is_finite() {
            return Err(EnvelopeBallisticsError::InvalidSignalSample);
        }
        let gated_norm = if gate_active {
            let denom = (1.0 - self.dead_zone_threshold).max(MIN_RANGE_SPAN);
            ((raw_envelope - self.dead_zone_threshold) / denom).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let polarized = match self.polarity {
            OutputPolarity::Normal => gated_norm,
            OutputPolarity::Inverted => 1.0 - gated_norm,
        };
        let mapped = match self.output_range {
            OutputRangeMode::Unipolar => {
                self.output_min + polarized * (self.output_max - self.output_min)
            }
            OutputRangeMode::Bipolar => {
                let bipolar_unit = polarized * 2.0 - 1.0;
                let center = 0.5 * (self.output_min + self.output_max);
                let half_span = 0.5 * (self.output_max - self.output_min);
                center + bipolar_unit * half_span
            }
        };
        Ok(mapped.clamp(self.output_min, self.output_max))
    }

    pub fn process_block(
        &self,
        samples: &[f64],
    ) -> Result<(Vec<EnvelopeTracePoint>, EnvelopeAuditSummary), EnvelopeBallisticsError> {
        if samples.is_empty() {
            return Err(EnvelopeBallisticsError::EmptySignalBlock);
        }
        let coeffs = self.compile_coefficients()?;
        let mut state = EnvelopeFollowerState::new();
        let mut trace = Vec::with_capacity(samples.len());
        let mut peak_detected = 0.0_f64;
        let mut min_output = f64::INFINITY;
        let mut max_output = f64::NEG_INFINITY;
        let mut active_samples = 0_usize;
        let mut digest = self.digest_fnv1a64()?;

        for sample in samples {
            let point = state.process_sample(self, &coeffs, *sample)?;
            if point.detected_level > peak_detected {
                peak_detected = point.detected_level;
            }
            if point.mapped_output < min_output {
                min_output = point.mapped_output;
            }
            if point.mapped_output > max_output {
                max_output = point.mapped_output;
            }
            if point.gate_active {
                active_samples = active_samples.saturating_add(1);
            }
            digest = fnv1a_update_f64(digest, point.envelope_raw);
            digest = fnv1a_update_f64(digest, point.mapped_output);
            trace.push(point);
        }

        let summary = EnvelopeAuditSummary {
            peak_detected,
            min_output,
            max_output,
            active_samples,
            hold_samples_used: coeffs.hold_samples,
            digest_fnv1a64: digest,
        };
        Ok((trace, summary))
    }

    pub fn digest_fnv1a64(&self) -> Result<u64, EnvelopeBallisticsError> {
        self.validate()?;
        let mut h = FNV1A_OFFSET_BASIS;
        h = fnv1a_update_f64(h, self.sample_rate_hz);
        h = fnv1a_update_f64(h, self.attack_ms);
        h = fnv1a_update_f64(h, self.hold_ms);
        h = fnv1a_update_f64(h, self.release_ms);
        h = fnv1a_update_f64(h, self.rms_window_ms);
        h = fnv1a_update_f64(h, self.rms_weight);
        h = fnv1a_update_u64(
            h,
            match self.detection_mode {
                DetectionMode::Peak => 1,
                DetectionMode::Rms => 2,
                DetectionMode::Hybrid => 3,
            },
        );
        h = fnv1a_update_u64(
            h,
            match self.polarity {
                OutputPolarity::Normal => 1,
                OutputPolarity::Inverted => 2,
            },
        );
        h = fnv1a_update_f64(h, self.dead_zone_threshold);
        h = fnv1a_update_f64(h, self.hysteresis_width);
        h = fnv1a_update_u64(
            h,
            match self.output_range {
                OutputRangeMode::Unipolar => 1,
                OutputRangeMode::Bipolar => 2,
            },
        );
        h = fnv1a_update_f64(h, self.output_min);
        h = fnv1a_update_f64(h, self.output_max);
        Ok(h)
    }

    pub fn compare_response_summary(
        &self,
        other: &Self,
        samples: &[f64],
    ) -> Result<BTreeMap<String, f64>, EnvelopeBallisticsError> {
        let (_, left) = self.process_block(samples)?;
        let (_, right) = other.process_block(samples)?;
        let mut metrics = BTreeMap::new();
        metrics.insert(
            "peak_detected_delta".to_string(),
            right.peak_detected - left.peak_detected,
        );
        metrics.insert(
            "min_output_delta".to_string(),
            right.min_output - left.min_output,
        );
        metrics.insert(
            "max_output_delta".to_string(),
            right.max_output - left.max_output,
        );
        metrics.insert(
            "active_samples_delta".to_string(),
            (right.active_samples as f64) - (left.active_samples as f64),
        );
        Ok(metrics)
    }
}

fn time_ms_to_pole_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let time_s = time_ms * 0.001;
    let exponent = -1.0 / (time_s * sample_rate_hz);
    exponent.exp().clamp(0.0, 1.0 - 1.0e-12)
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let canonical = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_bytes(hash, &canonical.to_bits().to_le_bytes())
}

#[cfg(test)]
mod tests;
