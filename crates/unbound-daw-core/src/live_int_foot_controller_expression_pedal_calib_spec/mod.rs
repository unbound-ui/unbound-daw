use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_RAW_ADC: u16 = 16_383;
const DEFAULT_MIN_SPAN: u16 = 256;
const MAX_DEADZONE_RATIO: f64 = 0.45;
const MAX_COMBINED_DEADZONE: f64 = 0.90;
const MAX_HYSTERESIS: f64 = 0.10;
const MAX_DEBOUNCE_MS: u32 = 250;
const MIN_GAMMA: f64 = 0.2;
const MAX_GAMMA: f64 = 5.0;
const ENDPOINT_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PedalPolarity {
    TipWiper,
    RingWiper,
    InvertedRange,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResponseCurve {
    Linear,
    Exponential { gamma: f64 },
    Logarithmic { gamma: f64 },
    SCurve { tension: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SmoothingMode {
    Off,
    Ema { alpha: f64 },
    DualSpeed { rise_alpha: f64, fall_alpha: f64 },
    Slewed { max_delta_per_ms: f64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalCalibConfig {
    pub pedal_id: String,
    pub label: String,
    pub raw_min: u16,
    pub raw_max: u16,
    pub min_span: u16,
    pub low_deadzone_ratio: f64,
    pub high_deadzone_ratio: f64,
    pub hysteresis_threshold: f64,
    pub debounce_hold_ms: u32,
    pub polarity: PedalPolarity,
    pub curve: ResponseCurve,
    pub smoothing: SmoothingMode,
    pub midi_channel: u8,
    pub midi_cc: u8,
}

impl PedalCalibConfig {
    pub fn default_stage(pedal_id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            pedal_id: pedal_id.into(),
            label: label.into(),
            raw_min: 128,
            raw_max: 16_255,
            min_span: DEFAULT_MIN_SPAN,
            low_deadzone_ratio: 0.03,
            high_deadzone_ratio: 0.03,
            hysteresis_threshold: 0.008,
            debounce_hold_ms: 6,
            polarity: PedalPolarity::TipWiper,
            curve: ResponseCurve::Linear,
            smoothing: SmoothingMode::Ema { alpha: 0.35 },
            midi_channel: 1,
            midi_cc: 11,
        }
    }

    pub fn validate(&self) -> Result<(), PedalCalibError> {
        if self.pedal_id.trim().is_empty() {
            return Err(PedalCalibError::EmptyPedalId);
        }
        if self.min_span == 0 {
            return Err(PedalCalibError::InvalidRawRange {
                raw_min: self.raw_min,
                raw_max: self.raw_max,
                min_span: self.min_span,
            });
        }
        if self.raw_max > MAX_RAW_ADC
            || self.raw_min >= self.raw_max
            || self.raw_max - self.raw_min < self.min_span
        {
            return Err(PedalCalibError::InvalidRawRange {
                raw_min: self.raw_min,
                raw_max: self.raw_max,
                min_span: self.min_span,
            });
        }
        if !self.low_deadzone_ratio.is_finite()
            || !self.high_deadzone_ratio.is_finite()
            || self.low_deadzone_ratio < 0.0
            || self.high_deadzone_ratio < 0.0
            || self.low_deadzone_ratio > MAX_DEADZONE_RATIO
            || self.high_deadzone_ratio > MAX_DEADZONE_RATIO
            || self.low_deadzone_ratio + self.high_deadzone_ratio >= MAX_COMBINED_DEADZONE
        {
            return Err(PedalCalibError::InvalidDeadzone {
                low: self.low_deadzone_ratio,
                high: self.high_deadzone_ratio,
            });
        }
        if !self.hysteresis_threshold.is_finite()
            || self.hysteresis_threshold < 0.0
            || self.hysteresis_threshold > MAX_HYSTERESIS
        {
            return Err(PedalCalibError::InvalidHysteresis(
                self.hysteresis_threshold,
            ));
        }
        if self.debounce_hold_ms > MAX_DEBOUNCE_MS {
            return Err(PedalCalibError::InvalidDebounceMs(self.debounce_hold_ms));
        }
        match self.curve {
            ResponseCurve::Linear => {}
            ResponseCurve::Exponential { gamma } | ResponseCurve::Logarithmic { gamma } => {
                if !gamma.is_finite() || !(MIN_GAMMA..=MAX_GAMMA).contains(&gamma) {
                    return Err(PedalCalibError::InvalidCurveParam(format!(
                        "响应曲线指数必须在 {MIN_GAMMA}..={MAX_GAMMA} 范围内，当前为 {gamma}"
                    )));
                }
            }
            ResponseCurve::SCurve { tension } => {
                if !tension.is_finite() || !(0.0..=1.0).contains(&tension) {
                    return Err(PedalCalibError::InvalidCurveParam(format!(
                        "S 形曲线张力必须在 0.0..=1.0 范围内，当前为 {tension}"
                    )));
                }
            }
        }
        match self.smoothing {
            SmoothingMode::Off => {}
            SmoothingMode::Ema { alpha } => {
                if !alpha.is_finite() || alpha <= 0.0 || alpha > 1.0 {
                    return Err(PedalCalibError::InvalidSmoothingParam(format!(
                        "EMA 平滑系数必须在 (0.0, 1.0] 范围内，当前为 {alpha}"
                    )));
                }
            }
            SmoothingMode::DualSpeed {
                rise_alpha,
                fall_alpha,
            } => {
                if !rise_alpha.is_finite()
                    || !fall_alpha.is_finite()
                    || rise_alpha <= 0.0
                    || rise_alpha > 1.0
                    || fall_alpha <= 0.0
                    || fall_alpha > 1.0
                {
                    return Err(PedalCalibError::InvalidSmoothingParam(format!(
                        "双速平滑系数必须在 (0.0, 1.0] 范围内，当前为 rise={rise_alpha}, fall={fall_alpha}"
                    )));
                }
            }
            SmoothingMode::Slewed { max_delta_per_ms } => {
                if !max_delta_per_ms.is_finite() || max_delta_per_ms <= 0.0 {
                    return Err(PedalCalibError::InvalidSmoothingParam(format!(
                        "斜率限幅速率必须大于 0.0，当前为 {max_delta_per_ms}"
                    )));
                }
            }
        }
        if !(1..=16).contains(&self.midi_channel) || self.midi_cc > 127 {
            return Err(PedalCalibError::InvalidMidiMapping {
                channel: self.midi_channel,
                cc: self.midi_cc,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PedalCalibError {
    EmptyPedalId,
    InvalidRawRange {
        raw_min: u16,
        raw_max: u16,
        min_span: u16,
    },
    InvalidDeadzone {
        low: f64,
        high: f64,
    },
    InvalidHysteresis(f64),
    InvalidDebounceMs(u32),
    InvalidCurveParam(String),
    InvalidSmoothingParam(String),
    InvalidMidiMapping {
        channel: u8,
        cc: u8,
    },
    InvalidSample(String),
    DuplicatePedalId(String),
    UnknownPedalId(String),
    PedalLocked(String),
    CalibrationCaptureEmpty,
}

impl fmt::Display for PedalCalibError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPedalId => write!(f, "踏板标识不能为空"),
            Self::InvalidRawRange {
                raw_min,
                raw_max,
                min_span,
            } => write!(
                f,
                "无效原始校准区间：min={raw_min}，max={raw_max}，最小跨度={min_span}（上限 {MAX_RAW_ADC}）"
            ),
            Self::InvalidDeadzone { low, high } => write!(
                f,
                "无效死区比例：低端={low}，高端={high}（单项上限 {MAX_DEADZONE_RATIO}，合计须小于 {MAX_COMBINED_DEADZONE}）"
            ),
            Self::InvalidHysteresis(v) => {
                write!(f, "无效滞回阈值：{v}（允许范围 0.0..={MAX_HYSTERESIS}）")
            }
            Self::InvalidDebounceMs(ms) => {
                write!(f, "无效消抖保持时间：{ms} ms（上限 {MAX_DEBOUNCE_MS} ms）")
            }
            Self::InvalidCurveParam(msg) => write!(f, "无效曲线参数：{msg}"),
            Self::InvalidSmoothingParam(msg) => write!(f, "无效平滑滤波参数：{msg}"),
            Self::InvalidMidiMapping { channel, cc } => {
                write!(
                    f,
                    "无效 MIDI 映射：通道={channel}（1..=16），CC={cc}（0..=127）"
                )
            }
            Self::InvalidSample(msg) => write!(f, "无效采样数据：{msg}"),
            Self::DuplicatePedalId(id) => write!(f, "踏板标识已存在：{id}"),
            Self::UnknownPedalId(id) => write!(f, "未找到踏板配置：{id}"),
            Self::PedalLocked(id) => write!(f, "踏板校准已锁定，禁止覆盖：{id}"),
            Self::CalibrationCaptureEmpty => write!(f, "校准采集样本为空，无法计算有效范围"),
        }
    }
}

impl std::error::Error for PedalCalibError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawCalibrationCapture {
    min_observed: Option<u16>,
    max_observed: Option<u16>,
    sample_count: u64,
    clipped_low_count: u64,
    clipped_high_count: u64,
}

impl Default for RawCalibrationCapture {
    fn default() -> Self {
        Self::new()
    }
}

impl RawCalibrationCapture {
    pub fn new() -> Self {
        Self {
            min_observed: None,
            max_observed: None,
            sample_count: 0,
            clipped_low_count: 0,
            clipped_high_count: 0,
        }
    }

    pub fn push_sample(&mut self, raw: u16) -> Result<(), PedalCalibError> {
        if raw > MAX_RAW_ADC {
            return Err(PedalCalibError::InvalidSample(format!(
                "原始采样值 {raw} 超出 14 位范围上限 {MAX_RAW_ADC}"
            )));
        }
        self.min_observed = Some(match self.min_observed {
            Some(prev) => prev.min(raw),
            None => raw,
        });
        self.max_observed = Some(match self.max_observed {
            Some(prev) => prev.max(raw),
            None => raw,
        });
        if raw == 0 {
            self.clipped_low_count += 1;
        }
        if raw == MAX_RAW_ADC {
            self.clipped_high_count += 1;
        }
        self.sample_count += 1;
        Ok(())
    }

    pub fn sample_count(&self) -> u64 {
        self.sample_count
    }

    pub fn clipped_low_count(&self) -> u64 {
        self.clipped_low_count
    }

    pub fn clipped_high_count(&self) -> u64 {
        self.clipped_high_count
    }

    pub fn finish_into_range(
        &self,
        min_span: u16,
        margin_ratio: f64,
    ) -> Result<(u16, u16), PedalCalibError> {
        let (Some(obs_min), Some(obs_max)) = (self.min_observed, self.max_observed) else {
            return Err(PedalCalibError::CalibrationCaptureEmpty);
        };
        if !margin_ratio.is_finite() || !(0.0..=0.25).contains(&margin_ratio) {
            return Err(PedalCalibError::InvalidDeadzone {
                low: margin_ratio,
                high: margin_ratio,
            });
        }
        let span = obs_max.saturating_sub(obs_min);
        if min_span == 0 || span < min_span {
            return Err(PedalCalibError::InvalidRawRange {
                raw_min: obs_min,
                raw_max: obs_max,
                min_span,
            });
        }
        let inset = (f64::from(span) * margin_ratio).round() as u16;
        let cal_min = obs_min.saturating_add(inset);
        let cal_max = obs_max.saturating_sub(inset);
        if cal_max <= cal_min || cal_max - cal_min < min_span {
            return Err(PedalCalibError::InvalidRawRange {
                raw_min: cal_min,
                raw_max: cal_max,
                min_span,
            });
        }
        Ok((cal_min, cal_max))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalSampleOutput {
    pub raw: u16,
    pub normalized: f64,
    pub shaped: f64,
    pub smoothed: f64,
    pub midi_7bit: u8,
    pub midi_14bit: u16,
    pub emitted: bool,
    pub in_low_deadzone: bool,
    pub in_high_deadzone: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PedalProcessorStats {
    pub total_samples: u64,
    pub emitted_count: u64,
    pub suppressed_count: u64,
    pub endpoint_snap_count: u64,
}

#[derive(Debug, Clone)]
pub struct PedalProcessor {
    config: PedalCalibConfig,
    last_timestamp_ms: Option<u64>,
    last_emit_ms: Option<u64>,
    last_emitted: Option<f64>,
    smoothed_value: Option<f64>,
    total_samples: u64,
    emitted_count: u64,
    suppressed_count: u64,
    endpoint_snap_count: u64,
}

impl PedalProcessor {
    pub fn new(config: PedalCalibConfig) -> Result<Self, PedalCalibError> {
        config.validate()?;
        Ok(Self {
            config,
            last_timestamp_ms: None,
            last_emit_ms: None,
            last_emitted: None,
            smoothed_value: None,
            total_samples: 0,
            emitted_count: 0,
            suppressed_count: 0,
            endpoint_snap_count: 0,
        })
    }

    pub fn config(&self) -> &PedalCalibConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.last_timestamp_ms = None;
        self.last_emit_ms = None;
        self.last_emitted = None;
        self.smoothed_value = None;
        self.total_samples = 0;
        self.emitted_count = 0;
        self.suppressed_count = 0;
        self.endpoint_snap_count = 0;
    }

    pub fn stats(&self) -> PedalProcessorStats {
        PedalProcessorStats {
            total_samples: self.total_samples,
            emitted_count: self.emitted_count,
            suppressed_count: self.suppressed_count,
            endpoint_snap_count: self.endpoint_snap_count,
        }
    }

    pub fn process_sample(
        &mut self,
        raw: u16,
        timestamp_ms: u64,
    ) -> Result<PedalSampleOutput, PedalCalibError> {
        if raw > MAX_RAW_ADC {
            return Err(PedalCalibError::InvalidSample(format!(
                "原始采样值 {raw} 超出 14 位范围上限 {MAX_RAW_ADC}"
            )));
        }
        let delta_ms = match self.last_timestamp_ms {
            Some(prev) if timestamp_ms < prev => {
                return Err(PedalCalibError::InvalidSample(format!(
                    "采样时间戳必须单调递增：上一次={prev} ms，当前={timestamp_ms} ms"
                )));
            }
            Some(prev) => timestamp_ms - prev,
            None => 0,
        };
        self.last_timestamp_ms = Some(timestamp_ms);
        self.total_samples += 1;

        let span = f64::from(self.config.raw_max - self.config.raw_min);
        let clamped_raw = raw.clamp(self.config.raw_min, self.config.raw_max);
        let mut linear = f64::from(clamped_raw - self.config.raw_min) / span;
        match self.config.polarity {
            PedalPolarity::TipWiper => {}
            PedalPolarity::RingWiper | PedalPolarity::InvertedRange => {
                linear = 1.0 - linear;
            }
        }

        let low = self.config.low_deadzone_ratio;
        let high = 1.0 - self.config.high_deadzone_ratio;
        let (normalized, in_low_deadzone, in_high_deadzone) = if linear <= low {
            (0.0, true, false)
        } else if linear >= high {
            (1.0, false, true)
        } else {
            ((linear - low) / (high - low), false, false)
        };

        let shaped = apply_curve(normalized, self.config.curve);
        let smoothed =
            apply_smoothing(self.smoothed_value, shaped, delta_ms, self.config.smoothing);
        let snapped = if in_low_deadzone
            && (smoothed <= self.config.hysteresis_threshold || smoothed <= ENDPOINT_EPSILON)
        {
            self.endpoint_snap_count += 1;
            0.0
        } else if in_high_deadzone
            && (1.0 - smoothed <= self.config.hysteresis_threshold
                || 1.0 - smoothed <= ENDPOINT_EPSILON)
        {
            self.endpoint_snap_count += 1;
            1.0
        } else {
            smoothed.clamp(0.0, 1.0)
        };
        self.smoothed_value = Some(snapped);

        let emitted = match (self.last_emitted, self.last_emit_ms) {
            (None, _) => true,
            (Some(prev), Some(last_ts)) => {
                let is_endpoint_change =
                    (snapped == 0.0 && prev > 0.0) || (snapped == 1.0 && prev < 1.0);
                if is_endpoint_change {
                    true
                } else {
                    let delta_val = (snapped - prev).abs();
                    let elapsed = timestamp_ms.saturating_sub(last_ts);
                    delta_val >= self.config.hysteresis_threshold
                        && elapsed >= u64::from(self.config.debounce_hold_ms)
                }
            }
            (Some(prev), None) => (snapped - prev).abs() >= self.config.hysteresis_threshold,
        };

        if emitted {
            self.last_emitted = Some(snapped);
            self.last_emit_ms = Some(timestamp_ms);
            self.emitted_count += 1;
        } else {
            self.suppressed_count += 1;
        }

        let effective = match self.last_emitted {
            Some(v) => v,
            None => snapped,
        };
        let midi_7bit = (effective * 127.0).round().clamp(0.0, 127.0) as u8;
        let midi_14bit = (effective * f64::from(MAX_RAW_ADC))
            .round()
            .clamp(0.0, f64::from(MAX_RAW_ADC)) as u16;

        Ok(PedalSampleOutput {
            raw,
            normalized,
            shaped,
            smoothed: snapped,
            midi_7bit,
            midi_14bit,
            emitted,
            in_low_deadzone,
            in_high_deadzone,
        })
    }
}

fn apply_curve(x: f64, curve: ResponseCurve) -> f64 {
    let v = x.clamp(0.0, 1.0);
    match curve {
        ResponseCurve::Linear => v,
        ResponseCurve::Exponential { gamma } => v.powf(gamma).clamp(0.0, 1.0),
        ResponseCurve::Logarithmic { gamma } => {
            if gamma <= 1.0 {
                v.powf(gamma).clamp(0.0, 1.0)
            } else {
                v.powf(1.0 / gamma).clamp(0.0, 1.0)
            }
        }
        ResponseCurve::SCurve { tension } => {
            let smooth = v * v * (3.0 - 2.0 * v);
            (v + tension * (smooth - v)).clamp(0.0, 1.0)
        }
    }
}

fn apply_smoothing(prev: Option<f64>, target: f64, delta_ms: u64, mode: SmoothingMode) -> f64 {
    let Some(p) = prev else {
        return target.clamp(0.0, 1.0);
    };
    let t = target.clamp(0.0, 1.0);
    match mode {
        SmoothingMode::Off => t,
        SmoothingMode::Ema { alpha } => (p + alpha * (t - p)).clamp(0.0, 1.0),
        SmoothingMode::DualSpeed {
            rise_alpha,
            fall_alpha,
        } => {
            let alpha = if t >= p { rise_alpha } else { fall_alpha };
            (p + alpha * (t - p)).clamp(0.0, 1.0)
        }
        SmoothingMode::Slewed { max_delta_per_ms } => {
            let max_step = max_delta_per_ms * delta_ms as f64;
            let diff = t - p;
            if diff.abs() <= max_step {
                t
            } else {
                (p + diff.signum() * max_step).clamp(0.0, 1.0)
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct PedalCalibrationRegistry {
    configs: BTreeMap<String, PedalCalibConfig>,
    locked_ids: BTreeSet<String>,
}

impl PedalCalibrationRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, config: PedalCalibConfig) -> Result<(), PedalCalibError> {
        config.validate()?;
        if self.configs.contains_key(&config.pedal_id) {
            return Err(PedalCalibError::DuplicatePedalId(config.pedal_id));
        }
        self.configs.insert(config.pedal_id.clone(), config);
        Ok(())
    }

    pub fn update(&mut self, config: PedalCalibConfig) -> Result<(), PedalCalibError> {
        config.validate()?;
        if !self.configs.contains_key(&config.pedal_id) {
            return Err(PedalCalibError::UnknownPedalId(config.pedal_id));
        }
        if self.locked_ids.contains(&config.pedal_id) {
            return Err(PedalCalibError::PedalLocked(config.pedal_id));
        }
        self.configs.insert(config.pedal_id.clone(), config);
        Ok(())
    }

    pub fn remove(&mut self, pedal_id: &str) -> Result<PedalCalibConfig, PedalCalibError> {
        if self.locked_ids.contains(pedal_id) {
            return Err(PedalCalibError::PedalLocked(pedal_id.to_string()));
        }
        self.configs
            .remove(pedal_id)
            .ok_or_else(|| PedalCalibError::UnknownPedalId(pedal_id.to_string()))
    }

    pub fn get(&self, pedal_id: &str) -> Option<&PedalCalibConfig> {
        self.configs.get(pedal_id)
    }

    pub fn lock(&mut self, pedal_id: &str) -> Result<(), PedalCalibError> {
        if !self.configs.contains_key(pedal_id) {
            return Err(PedalCalibError::UnknownPedalId(pedal_id.to_string()));
        }
        self.locked_ids.insert(pedal_id.to_string());
        Ok(())
    }

    pub fn unlock(&mut self, pedal_id: &str) -> Result<(), PedalCalibError> {
        if !self.configs.contains_key(pedal_id) {
            return Err(PedalCalibError::UnknownPedalId(pedal_id.to_string()));
        }
        self.locked_ids.remove(pedal_id);
        Ok(())
    }

    pub fn is_locked(&self, pedal_id: &str) -> bool {
        self.locked_ids.contains(pedal_id)
    }

    pub fn pedal_ids(&self) -> Vec<String> {
        self.configs.keys().cloned().collect()
    }

    pub fn active_midi_mappings(&self) -> BTreeSet<(u8, u8)> {
        self.configs
            .values()
            .map(|c| (c.midi_channel, c.midi_cc))
            .collect()
    }
}

#[cfg(test)]
mod tests;
