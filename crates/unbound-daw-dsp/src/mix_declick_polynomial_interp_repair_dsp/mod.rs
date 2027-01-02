#![cfg_attr(not(test), no_std)]

const MIN_FRAME_LEN: usize = 5;
const MAX_CLICK_SAMPLES_LIMIT: usize = 64;
const MAX_NOISE_EST_SAMPLES: usize = 256;
const MAX_GUARD_SAMPLES: usize = 2;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
const DEFAULT_SENSITIVITY_SIGMA: f32 = 6.0;
const DEFAULT_ABS_THRESHOLD_FLOOR: f32 = 0.02;
const DEFAULT_MAX_CLICK_SAMPLES: usize = 12;
const DEFAULT_MIN_SEPARATION_SAMPLES: usize = 4;
const DEFAULT_GUARD_SAMPLES: usize = 1;
const DEFAULT_STRENGTH: f32 = 1.0;
const MAD_TO_SIGMA_FACTOR: f32 = 1.482_602_2;
const MIN_SIGMA_FLOOR: f32 = 1.0e-6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclickError {
    InvalidSampleRate,
    InvalidSensitivity,
    InvalidFloorThreshold,
    InvalidMaxClickSamples,
    InvalidMinSeparation,
    InvalidGuardSamples,
    InvalidStrength,
    InvalidFrameLength,
    NonFiniteInputSample,
    OutputBufferLengthMismatch,
    BoundaryAnchorUnavailable,
    InvalidRepairSpan,
    EventCapacityExceeded,
}

impl DeclickError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数",
            Self::InvalidSensitivity => "检测灵敏度倍率必须为有限正数",
            Self::InvalidFloorThreshold => "绝对底噪阈值必须为有限非负数",
            Self::InvalidMaxClickSamples => "单次爆音最大修复长度必须在 1 到 64 之间",
            Self::InvalidMinSeparation => "相邻爆音最小间隔必须不超过最大修复长度",
            Self::InvalidGuardSamples => "边界保护扩展样点数必须在 0 到 2 之间",
            Self::InvalidStrength => "修复强度必须在 0.0 到 1.0 之间",
            Self::InvalidFrameLength => {
                "音频缓冲帧长至少需要 5 个样点才能执行二阶差分检测与三次插值"
            }
            Self::NonFiniteInputSample => "输入音频缓冲包含非有限浮点样点",
            Self::OutputBufferLengthMismatch => "输出缓冲长度与输入缓冲长度不一致",
            Self::BoundaryAnchorUnavailable => "修复区间两侧缺少足够的三次插值锚点样点",
            Self::InvalidRepairSpan => "修复区间索引非法或为空",
            Self::EventCapacityExceeded => "检测到的爆音事件数量超过事件缓冲区容量上限",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeclickConfig {
    pub sample_rate_hz: f32,
    pub sensitivity_sigma: f32,
    pub abs_threshold_floor: f32,
    pub max_click_samples: usize,
    pub min_separation_samples: usize,
    pub guard_samples: usize,
    pub preserve_unit_clip: bool,
    pub strength: f32,
}

impl DeclickConfig {
    pub fn default_config() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            sensitivity_sigma: DEFAULT_SENSITIVITY_SIGMA,
            abs_threshold_floor: DEFAULT_ABS_THRESHOLD_FLOOR,
            max_click_samples: DEFAULT_MAX_CLICK_SAMPLES,
            min_separation_samples: DEFAULT_MIN_SEPARATION_SAMPLES,
            guard_samples: DEFAULT_GUARD_SAMPLES,
            preserve_unit_clip: false,
            strength: DEFAULT_STRENGTH,
        }
    }

    pub fn validate(&self) -> Result<(), DeclickError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(DeclickError::InvalidSampleRate);
        }
        if !self.sensitivity_sigma.is_finite() || self.sensitivity_sigma <= 0.0 {
            return Err(DeclickError::InvalidSensitivity);
        }
        if !self.abs_threshold_floor.is_finite() || self.abs_threshold_floor < 0.0 {
            return Err(DeclickError::InvalidFloorThreshold);
        }
        if self.max_click_samples == 0 || self.max_click_samples > MAX_CLICK_SAMPLES_LIMIT {
            return Err(DeclickError::InvalidMaxClickSamples);
        }
        if self.min_separation_samples > self.max_click_samples {
            return Err(DeclickError::InvalidMinSeparation);
        }
        if self.guard_samples > MAX_GUARD_SAMPLES {
            return Err(DeclickError::InvalidGuardSamples);
        }
        if !self.strength.is_finite() || self.strength < 0.0 || self.strength > 1.0 {
            return Err(DeclickError::InvalidStrength);
        }
        Ok(())
    }
}

impl Default for DeclickConfig {
    fn default() -> Self {
        Self::default_config()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClickEvent {
    pub start: usize,
    pub end: usize,
    pub peak_d2: f32,
    pub threshold_used: f32,
    pub max_correction: f32,
}

impl ClickEvent {
    pub fn empty() -> Self {
        Self {
            start: 0,
            end: 0,
            peak_d2: 0.0,
            threshold_used: 0.0,
            max_correction: 0.0,
        }
    }

    pub fn width(&self) -> usize {
        self.end.saturating_sub(self.start)
    }
}

impl Default for ClickEvent {
    fn default() -> Self {
        Self::empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeclickStats {
    pub samples_processed: usize,
    pub clicks_detected: usize,
    pub samples_repaired: usize,
    pub clicks_skipped_too_wide: usize,
    pub noise_floor_d2: f32,
    pub effective_threshold: f32,
    pub max_d2_observed: f32,
    pub max_correction: f32,
}

impl DeclickStats {
    pub fn empty() -> Self {
        Self {
            samples_processed: 0,
            clicks_detected: 0,
            samples_repaired: 0,
            clicks_skipped_too_wide: 0,
            noise_floor_d2: 0.0,
            effective_threshold: 0.0,
            max_d2_observed: 0.0,
            max_correction: 0.0,
        }
    }
}

impl Default for DeclickStats {
    fn default() -> Self {
        Self::empty()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DeclickProcessor {
    config: DeclickConfig,
    last_stats: DeclickStats,
}

impl DeclickProcessor {
    pub fn new(config: DeclickConfig) -> Result<Self, DeclickError> {
        config.validate()?;
        Ok(Self {
            config,
            last_stats: DeclickStats::empty(),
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

    pub fn last_stats(&self) -> DeclickStats {
        self.last_stats
    }

    pub fn reset(&mut self) {
        self.last_stats = DeclickStats::empty();
    }

    pub fn process_into(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        events: &mut [ClickEvent],
    ) -> Result<DeclickStats, DeclickError> {
        if input.len() != output.len() {
            return Err(DeclickError::OutputBufferLengthMismatch);
        }
        output.copy_from_slice(input);
        self.process_in_place(output, events)
    }

    pub fn process_in_place(
        &mut self,
        buffer: &mut [f32],
        events: &mut [ClickEvent],
    ) -> Result<DeclickStats, DeclickError> {
        self.config.validate()?;
        let len = buffer.len();
        if len < MIN_FRAME_LEN {
            return Err(DeclickError::InvalidFrameLength);
        }

        let mut max_d2_observed = 0.0_f32;
        for sample in buffer.iter() {
            if !sample.is_finite() {
                return Err(DeclickError::NonFiniteInputSample);
            }
        }

        let noise_floor_d2 = estimate_noise_floor_d2(buffer)?;
        let sigma_est = max_f32(noise_floor_d2 * MAD_TO_SIGMA_FACTOR, MIN_SIGMA_FLOOR);
        let effective_threshold = max_f32(
            self.config.abs_threshold_floor,
            self.config.sensitivity_sigma * sigma_est,
        );

        let mut stats = DeclickStats {
            samples_processed: len,
            clicks_detected: 0,
            samples_repaired: 0,
            clicks_skipped_too_wide: 0,
            noise_floor_d2,
            effective_threshold,
            max_d2_observed: 0.0,
            max_correction: 0.0,
        };

        let mut event_count = 0_usize;
        let mut active = false;
        let mut cur_start = 0_usize;
        let mut cur_end = 0_usize;
        let mut cur_peak_d2 = 0.0_f32;

        let scan_end = len - 2;
        let mut idx = 2_usize;
        while idx < scan_end {
            let d2_abs = abs_f32(buffer[idx + 1] - 2.0 * buffer[idx] + buffer[idx - 1]);
            if d2_abs > max_d2_observed {
                max_d2_observed = d2_abs;
            }
            if d2_abs > effective_threshold {
                if !active {
                    active = true;
                    cur_start = idx;
                    cur_end = idx + 1;
                    cur_peak_d2 = d2_abs;
                } else if idx.saturating_sub(cur_end) <= self.config.min_separation_samples {
                    cur_end = idx + 1;
                    if d2_abs > cur_peak_d2 {
                        cur_peak_d2 = d2_abs;
                    }
                } else {
                    commit_detected_event(
                        &self.config,
                        len,
                        cur_start,
                        cur_end,
                        cur_peak_d2,
                        effective_threshold,
                        events,
                        &mut event_count,
                        &mut stats,
                    )?;
                    cur_start = idx;
                    cur_end = idx + 1;
                    cur_peak_d2 = d2_abs;
                }
            }
            idx += 1;
        }

        if active {
            commit_detected_event(
                &self.config,
                len,
                cur_start,
                cur_end,
                cur_peak_d2,
                effective_threshold,
                events,
                &mut event_count,
                &mut stats,
            )?;
        }

        for ev in events.iter_mut().take(event_count) {
            let corr = repair_span_cubic(
                buffer,
                ev.start,
                ev.end,
                self.config.strength,
                self.config.preserve_unit_clip,
            )?;
            ev.max_correction = corr;
            stats.samples_repaired = stats.samples_repaired.saturating_add(ev.width());
            if corr > stats.max_correction {
                stats.max_correction = corr;
            }
        }

        stats.clicks_detected = event_count;
        stats.max_d2_observed = max_d2_observed;
        self.last_stats = stats;
        Ok(stats)
    }
}

#[inline]
fn abs_f32(v: f32) -> f32 {
    if v < 0.0 { -v } else { v }
}

#[inline]
fn abs_f64(v: f64) -> f64 {
    if v < 0.0 { -v } else { v }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

#[inline]
fn clamp_f32(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

#[allow(clippy::too_many_arguments)]
fn commit_detected_event(
    config: &DeclickConfig,
    buffer_len: usize,
    raw_start: usize,
    raw_end: usize,
    peak_d2: f32,
    threshold_used: f32,
    events: &mut [ClickEvent],
    event_count: &mut usize,
    stats: &mut DeclickStats,
) -> Result<(), DeclickError> {
    let min_allowed = 2_usize;
    let max_allowed = buffer_len - 2;
    let exp_start = raw_start
        .saturating_sub(config.guard_samples)
        .max(min_allowed);
    let exp_end = raw_end
        .saturating_add(config.guard_samples)
        .min(max_allowed);

    if exp_end <= exp_start {
        return Ok(());
    }

    let width = exp_end - exp_start;
    if width > config.max_click_samples {
        stats.clicks_skipped_too_wide = stats.clicks_skipped_too_wide.saturating_add(1);
        return Ok(());
    }

    if *event_count > 0 {
        let prev = &mut events[*event_count - 1];
        if exp_start <= prev.end {
            let merged_end = if exp_end > prev.end {
                exp_end
            } else {
                prev.end
            };
            let merged_width = merged_end.saturating_sub(prev.start);
            if merged_width <= config.max_click_samples {
                prev.end = merged_end;
                if peak_d2 > prev.peak_d2 {
                    prev.peak_d2 = peak_d2;
                }
                return Ok(());
            }
            stats.clicks_skipped_too_wide = stats.clicks_skipped_too_wide.saturating_add(1);
            return Ok(());
        }
    }

    if *event_count >= events.len() {
        return Err(DeclickError::EventCapacityExceeded);
    }

    events[*event_count] = ClickEvent {
        start: exp_start,
        end: exp_end,
        peak_d2,
        threshold_used,
        max_correction: 0.0,
    };
    *event_count += 1;
    Ok(())
}

pub fn compute_second_diff_at(samples: &[f32], index: usize) -> Option<f32> {
    if index == 0 || index + 1 >= samples.len() {
        return None;
    }
    let val = samples[index + 1] - 2.0 * samples[index] + samples[index - 1];
    if val.is_finite() { Some(val) } else { None }
}

pub fn estimate_noise_floor_d2(samples: &[f32]) -> Result<f32, DeclickError> {
    let len = samples.len();
    if len < MIN_FRAME_LEN {
        return Err(DeclickError::InvalidFrameLength);
    }
    let total_d2 = len - 2;
    let mut scratch = [0.0_f32; MAX_NOISE_EST_SAMPLES];
    let count = if total_d2 <= MAX_NOISE_EST_SAMPLES {
        total_d2
    } else {
        MAX_NOISE_EST_SAMPLES
    };

    let mut k = 0_usize;
    while k < count {
        let pos = if count == total_d2 {
            1 + k
        } else {
            1 + (k * (total_d2 - 1)) / (count - 1)
        };
        let d2 = samples[pos + 1] - 2.0 * samples[pos] + samples[pos - 1];
        if !d2.is_finite() {
            return Err(DeclickError::NonFiniteInputSample);
        }
        scratch[k] = abs_f32(d2);
        k += 1;
    }

    insertion_sort_f32(&mut scratch[..count]);
    let mid = count / 2;
    let median = if count % 2 == 1 {
        scratch[mid]
    } else {
        0.5 * (scratch[mid - 1] + scratch[mid])
    };
    Ok(median)
}

fn insertion_sort_f32(data: &mut [f32]) {
    let mut i = 1_usize;
    while i < data.len() {
        let key = data[i];
        let mut j = i;
        while j > 0 && data[j - 1] > key {
            data[j] = data[j - 1];
            j -= 1;
        }
        data[j] = key;
        i += 1;
    }
}

pub fn cubic_poly_interp_4pt(
    x_l2: f32,
    x_l1: f32,
    x_r0: f32,
    x_r1: f32,
    gap_len: usize,
    offset: usize,
) -> Result<f32, DeclickError> {
    if gap_len == 0 || offset >= gap_len {
        return Err(DeclickError::InvalidRepairSpan);
    }
    if !x_l2.is_finite() || !x_l1.is_finite() || !x_r0.is_finite() || !x_r1.is_finite() {
        return Err(DeclickError::NonFiniteInputSample);
    }

    let x0 = -1.0_f64;
    let x1 = 0.0_f64;
    let x2 = (gap_len + 1) as f64;
    let x3 = (gap_len + 2) as f64;
    let t = (offset + 1) as f64;

    let l0 = ((t - x1) * (t - x2) * (t - x3)) / ((x0 - x1) * (x0 - x2) * (x0 - x3));
    let l1 = ((t - x0) * (t - x2) * (t - x3)) / ((x1 - x0) * (x1 - x2) * (x1 - x3));
    let l2 = ((t - x0) * (t - x1) * (t - x3)) / ((x2 - x0) * (x2 - x1) * (x2 - x3));
    let l3 = ((t - x0) * (t - x1) * (t - x2)) / ((x3 - x0) * (x3 - x1) * (x3 - x2));

    let y = (x_l2 as f64) * l0 + (x_l1 as f64) * l1 + (x_r0 as f64) * l2 + (x_r1 as f64) * l3;
    if !y.is_finite() || abs_f64(y) > (f32::MAX as f64) {
        return Err(DeclickError::NonFiniteInputSample);
    }
    Ok(y as f32)
}

pub fn repair_span_cubic(
    buffer: &mut [f32],
    start: usize,
    end: usize,
    strength: f32,
    clamp_unit: bool,
) -> Result<f32, DeclickError> {
    if !strength.is_finite() || strength < 0.0 || strength > 1.0 {
        return Err(DeclickError::InvalidStrength);
    }
    if end <= start || end > buffer.len() {
        return Err(DeclickError::InvalidRepairSpan);
    }
    if start < 2 || end + 2 > buffer.len() {
        return Err(DeclickError::BoundaryAnchorUnavailable);
    }

    let x_l2 = buffer[start - 2];
    let x_l1 = buffer[start - 1];
    let x_r0 = buffer[end];
    let x_r1 = buffer[end + 1];
    let gap_len = end - start;

    let mut max_correction = 0.0_f32;
    let mut offset = 0_usize;
    while offset < gap_len {
        let interp = cubic_poly_interp_4pt(x_l2, x_l1, x_r0, x_r1, gap_len, offset)?;
        let orig = buffer[start + offset];
        let mut blended = orig + (interp - orig) * strength;
        if clamp_unit {
            blended = clamp_f32(blended, -1.0, 1.0);
        }
        let delta = abs_f32(blended - orig);
        if delta > max_correction {
            max_correction = delta;
        }
        buffer[start + offset] = blended;
        offset += 1;
    }

    Ok(max_correction)
}

#[cfg(test)]
mod tests;
