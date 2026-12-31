use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
const DEFAULT_SENSITIVITY: f32 = 4.5;
const MIN_SENSITIVITY: f32 = 0.5;
const MAX_SENSITIVITY: f32 = 20.0;
const DEFAULT_MIN_ABS_DIFF: f32 = 0.02;
const DEFAULT_MAX_CLICK_LEN: usize = 16;
const MAX_CLICK_LEN_LIMIT: usize = 64;
const DEFAULT_CONTEXT_SAMPLES: usize = 4;
const MIN_CONTEXT_SAMPLES: usize = 2;
const MAX_CONTEXT_SAMPLES: usize = 16;
const DEFAULT_GUARD_SAMPLES: usize = 1;
const MAX_GUARD_SAMPLES: usize = 4;
const LOCAL_WINDOW_HALF: usize = 16;
const LOCAL_WINDOW_CAP: usize = 33;
const MAD_TO_SIGMA: f32 = 1.482_6;
const MAX_RECORDED_SPANS: usize = 32;
const MAX_DETECTED_FLAG_GAP: usize = 1;
const EPS_SCALE: f32 = 1.0e-7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclickError {
    InvalidSampleRate,
    InvalidSensitivity,
    InvalidMinAbsDiff,
    InvalidMaxClickLen,
    InvalidContextSamples,
    InvalidGuardSamples,
    InvalidMix,
    InvalidBuffer,
    ChannelLengthMismatch,
    NonFiniteSample,
}

impl DeclickError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 到 384000 Hz 之间",
            Self::InvalidSensitivity => "检测灵敏度必须为有限值且位于 [0.5, 20.0] 之间",
            Self::InvalidMinAbsDiff => "最小二阶差分阈值必须为有限值且位于 [0.0, 1.0] 之间",
            Self::InvalidMaxClickLen => "最大爆音长度必须位于 [1, 64] 采样点之间",
            Self::InvalidContextSamples => "锚点上下文采样数必须位于 [2, 16] 之间",
            Self::InvalidGuardSamples => "爆音保护扩展采样数必须位于 [0, 4] 之间",
            Self::InvalidMix => "干湿比混合系数必须为有限值且位于 [0.0, 1.0] 之间",
            Self::InvalidBuffer => "输入音频缓冲区长度不足，无法完成爆音检测与样条插值",
            Self::ChannelLengthMismatch => "左右声道缓冲区长度不一致",
            Self::NonFiniteSample => "输入音频缓冲区包含非有限采样值",
        }
    }
}

impl fmt::Display for DeclickError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for DeclickError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeclickConfig {
    pub sample_rate_hz: f32,
    pub sensitivity: f32,
    pub min_abs_diff: f32,
    pub max_click_len: usize,
    pub context_samples: usize,
    pub guard_samples: usize,
    pub mix: f32,
}

impl Default for DeclickConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            sensitivity: DEFAULT_SENSITIVITY,
            min_abs_diff: DEFAULT_MIN_ABS_DIFF,
            max_click_len: DEFAULT_MAX_CLICK_LEN,
            context_samples: DEFAULT_CONTEXT_SAMPLES,
            guard_samples: DEFAULT_GUARD_SAMPLES,
            mix: 1.0,
        }
    }
}

impl DeclickConfig {
    pub fn default_for_rate(sample_rate_hz: f32) -> Result<Self, DeclickError> {
        let cfg = Self {
            sample_rate_hz,
            ..Self::default()
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), DeclickError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DeclickError::InvalidSampleRate);
        }
        if !self.sensitivity.is_finite()
            || self.sensitivity < MIN_SENSITIVITY
            || self.sensitivity > MAX_SENSITIVITY
        {
            return Err(DeclickError::InvalidSensitivity);
        }
        if !self.min_abs_diff.is_finite() || self.min_abs_diff < 0.0 || self.min_abs_diff > 1.0 {
            return Err(DeclickError::InvalidMinAbsDiff);
        }
        if self.max_click_len == 0 || self.max_click_len > MAX_CLICK_LEN_LIMIT {
            return Err(DeclickError::InvalidMaxClickLen);
        }
        if self.context_samples < MIN_CONTEXT_SAMPLES || self.context_samples > MAX_CONTEXT_SAMPLES
        {
            return Err(DeclickError::InvalidContextSamples);
        }
        if self.guard_samples > MAX_GUARD_SAMPLES {
            return Err(DeclickError::InvalidGuardSamples);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(DeclickError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClickSpan {
    pub start: usize,
    pub end: usize,
    pub peak_delta: f32,
}

impl ClickSpan {
    const fn empty() -> Self {
        Self {
            start: 0,
            end: 0,
            peak_delta: 0.0,
        }
    }

    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.end <= self.start
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeclickReport {
    pub clicks_detected: usize,
    pub samples_repaired: usize,
    pub max_repair_delta: f32,
    pub mean_abs_residual: f32,
    pub spans_truncated: bool,
    recorded_count: usize,
    spans: [ClickSpan; MAX_RECORDED_SPANS],
}

impl DeclickReport {
    const fn empty() -> Self {
        Self {
            clicks_detected: 0,
            samples_repaired: 0,
            max_repair_delta: 0.0,
            mean_abs_residual: 0.0,
            spans_truncated: false,
            recorded_count: 0,
            spans: [ClickSpan::empty(); MAX_RECORDED_SPANS],
        }
    }

    pub fn recorded_spans(&self) -> &[ClickSpan] {
        &self.spans[..self.recorded_count]
    }

    fn push_span(&mut self, span: ClickSpan) {
        if self.recorded_count < MAX_RECORDED_SPANS {
            self.spans[self.recorded_count] = span;
            self.recorded_count += 1;
        } else {
            self.spans_truncated = true;
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TransientDeclickProcessor {
    config: DeclickConfig,
    total_clicks_detected: u64,
    total_samples_repaired: u64,
}

impl TransientDeclickProcessor {
    pub fn new(config: DeclickConfig) -> Result<Self, DeclickError> {
        config.validate()?;
        Ok(Self {
            config,
            total_clicks_detected: 0,
            total_samples_repaired: 0,
        })
    }

    pub fn config(&self) -> DeclickConfig {
        self.config
    }

    pub fn set_config(&mut self, config: DeclickConfig) -> Result<(), DeclickError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn total_clicks_detected(&self) -> u64 {
        self.total_clicks_detected
    }

    pub fn total_samples_repaired(&self) -> u64 {
        self.total_samples_repaired
    }

    pub fn reset(&mut self) {
        self.total_clicks_detected = 0;
        self.total_samples_repaired = 0;
    }

    pub fn process_in_place(&mut self, samples: &mut [f32]) -> Result<DeclickReport, DeclickError> {
        let min_len = self
            .config
            .context_samples
            .saturating_mul(2)
            .saturating_add(1);
        let n = samples.len();
        if n < min_len {
            return Err(DeclickError::InvalidBuffer);
        }
        for &s in samples.iter() {
            if !s.is_finite() {
                return Err(DeclickError::NonFiniteSample);
            }
        }

        let mut report = DeclickReport::empty();
        let mut residual_sum: f64 = 0.0;
        let mut i = 1usize;
        let limit = n - 1;

        while i < limit {
            if !self.is_click_sample(samples, i) {
                i += 1;
                continue;
            }

            let raw_start = i;
            let mut raw_end = i + 1;
            let mut gap = 0usize;
            let mut scan = raw_end;
            while scan < limit {
                if self.is_click_sample(samples, scan) {
                    if scan - raw_end <= MAX_DETECTED_FLAG_GAP {
                        raw_end = scan + 1;
                        gap = 0;
                    } else {
                        break;
                    }
                } else {
                    gap += 1;
                    if gap > MAX_DETECTED_FLAG_GAP {
                        break;
                    }
                }
                scan += 1;
                if raw_end - raw_start > self.config.max_click_len {
                    break;
                }
            }

            let raw_len = raw_end - raw_start;
            if raw_len > self.config.max_click_len {
                i = raw_end;
                continue;
            }

            let span_start = raw_start.saturating_sub(self.config.guard_samples).max(1);
            let span_end = raw_end.saturating_add(self.config.guard_samples).min(limit);
            let span_len = span_end.saturating_sub(span_start);
            if span_len == 0 || span_len > self.config.max_click_len {
                i = raw_end;
                continue;
            }

            let mut scratch = [0.0f32; MAX_CLICK_LEN_LIMIT];
            let peak_delta = self.interpolate_span(samples, span_start, span_end, &mut scratch);
            for offset in 0..span_len {
                let idx = span_start + offset;
                let dry = samples[idx];
                let repaired = scratch[offset];
                let delta = (repaired - dry).abs();
                let blended = dry + self.config.mix * (repaired - dry);
                samples[idx] = blended;
                residual_sum += delta as f64;
            }

            report.clicks_detected += 1;
            report.samples_repaired += span_len;
            if peak_delta > report.max_repair_delta {
                report.max_repair_delta = peak_delta;
            }
            report.push_span(ClickSpan {
                start: span_start,
                end: span_end,
                peak_delta,
            });
            i = span_end + 1;
        }

        if report.samples_repaired > 0 {
            report.mean_abs_residual = (residual_sum / report.samples_repaired as f64) as f32;
        }
        self.total_clicks_detected = self
            .total_clicks_detected
            .saturating_add(report.clicks_detected as u64);
        self.total_samples_repaired = self
            .total_samples_repaired
            .saturating_add(report.samples_repaired as u64);
        Ok(report)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(DeclickReport, DeclickReport), DeclickError> {
        if left.len() != right.len() {
            return Err(DeclickError::ChannelLengthMismatch);
        }
        let left_report = self.process_in_place(left)?;
        let right_report = self.process_in_place(right)?;
        Ok((left_report, right_report))
    }

    fn is_click_sample(&self, samples: &[f32], idx: usize) -> bool {
        let d2 = second_diff_abs(samples, idx);
        if d2 <= self.config.min_abs_diff {
            return false;
        }
        let scale = local_robust_scale(samples, idx);
        let threshold = (self.config.sensitivity * scale).max(self.config.min_abs_diff);
        d2 > threshold
    }

    fn interpolate_span(
        &self,
        samples: &[f32],
        start: usize,
        end: usize,
        scratch: &mut [f32; MAX_CLICK_LEN_LIMIT],
    ) -> f32 {
        let left_idx = start - 1;
        let right_idx = end;
        let y0 = samples[left_idx];
        let y1 = samples[right_idx];
        let h = (right_idx - left_idx) as f32;
        let m0 = estimate_left_slope(samples, left_idx, self.config.context_samples);
        let m1 = estimate_right_slope(samples, right_idx, self.config.context_samples);

        let mut peak_delta = 0.0f32;
        let span_len = end - start;
        for offset in 0..span_len {
            let idx = start + offset;
            let t = (idx - left_idx) as f32 / h;
            let val = cubic_hermite(y0, y1, m0 * h, m1 * h, t);
            let safe_val = if val.is_finite() {
                val
            } else {
                y0 + t * (y1 - y0)
            };
            scratch[offset] = safe_val;
            let d = (safe_val - samples[idx]).abs();
            if d > peak_delta {
                peak_delta = d;
            }
        }
        peak_delta
    }
}

fn second_diff_abs(samples: &[f32], idx: usize) -> f32 {
    (samples[idx + 1] - 2.0 * samples[idx] + samples[idx - 1]).abs()
}

fn local_robust_scale(samples: &[f32], idx: usize) -> f32 {
    let n = samples.len();
    let start = idx.saturating_sub(LOCAL_WINDOW_HALF).max(1);
    let end = idx.saturating_add(LOCAL_WINDOW_HALF).min(n - 2);
    let mut vals = [0.0f32; LOCAL_WINDOW_CAP];
    let mut count = 0usize;
    let mut j = start;
    while j <= end && count < LOCAL_WINDOW_CAP {
        if j + 1 < idx || j > idx + 1 {
            vals[count] = second_diff_abs(samples, j);
            count += 1;
        }
        j += 1;
    }
    if count == 0 {
        return EPS_SCALE;
    }
    let slice = &mut vals[..count];
    insertion_sort(slice);
    let median = if count % 2 == 1 {
        slice[count / 2]
    } else {
        0.5 * (slice[count / 2 - 1] + slice[count / 2])
    };
    (MAD_TO_SIGMA * median).max(EPS_SCALE)
}

fn insertion_sort(slice: &mut [f32]) {
    let len = slice.len();
    let mut i = 1usize;
    while i < len {
        let key = slice[i];
        let mut j = i;
        while j > 0 && slice[j - 1] > key {
            slice[j] = slice[j - 1];
            j -= 1;
        }
        slice[j] = key;
        i += 1;
    }
}

fn estimate_left_slope(samples: &[f32], left_idx: usize, context: usize) -> f32 {
    if context >= 3 && left_idx >= 2 {
        return 0.5
            * (3.0 * samples[left_idx] - 4.0 * samples[left_idx - 1] + samples[left_idx - 2]);
    }
    if left_idx >= 1 {
        return samples[left_idx] - samples[left_idx - 1];
    }
    0.0
}

fn estimate_right_slope(samples: &[f32], right_idx: usize, context: usize) -> f32 {
    let n = samples.len();
    if context >= 3 && right_idx + 2 < n {
        return 0.5
            * (-3.0 * samples[right_idx] + 4.0 * samples[right_idx + 1] - samples[right_idx + 2]);
    }
    if right_idx + 1 < n {
        return samples[right_idx + 1] - samples[right_idx];
    }
    0.0
}

fn cubic_hermite(y0: f32, y1: f32, m0_h: f32, m1_h: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    h00 * y0 + h10 * m0_h + h01 * y1 + h11 * m1_h
}

#[cfg(test)]
mod tests;
