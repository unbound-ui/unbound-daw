#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_CHANNELS: usize = 32;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const DEFAULT_MIN_CUTOFF_HZ: f64 = 1.0;
const DEFAULT_MAX_CUTOFF_HZ: f64 = 200.0;
const DEFAULT_CUTOFF_HZ: f64 = 10.0;
const MIN_POLE_COEFF: f64 = 0.5;
const MAX_POLE_COEFF: f64 = 0.99999;
const MIN_SMOOTH_TIME_MS: f64 = 0.0;
const MAX_SMOOTH_TIME_MS: f64 = 500.0;
const DEFAULT_SMOOTH_TIME_MS: f64 = 5.0;
const MIN_RESET_FADE_MS: f64 = 0.0;
const MAX_RESET_FADE_MS: f64 = 50.0;
const DEFAULT_RESET_FADE_MS: f64 = 2.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const TWO_PI: f64 = 2.0 * core::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcBlockerError {
    InvalidSampleRate,
    InvalidCutoffRange,
    InvalidCutoffFrequency,
    InvalidPoleCoefficient,
    InvalidChannelCount,
    ChannelIndexOutOfRange,
    InvalidSmoothingTime,
    InvalidResetFadeTime,
    BufferLengthMismatch,
    NonFiniteParameter,
}

impl DcBlockerError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为 8000 至 768000 Hz 之间的有限正数",
            Self::InvalidCutoffRange => {
                "截止频率范围无效：需满足 0.1 Hz <= 最小 <= 最大 < 0.25 * 采样率"
            }
            Self::InvalidCutoffFrequency => "截止频率越界：超出当前允许的截止频率范围",
            Self::InvalidPoleCoefficient => {
                "隔直极点系数无效：必须为 0.5 至 0.99999 之间的有限数值"
            }
            Self::InvalidChannelCount => "通道数无效：必须在 1 至 32 之间",
            Self::ChannelIndexOutOfRange => "通道索引越界：超出已配置的活跃通道数",
            Self::InvalidSmoothingTime => "参数平滑时间无效：必须为 0 至 500 毫秒之间的有限数值",
            Self::InvalidResetFadeTime => {
                "复位防爆音淡入时间无效：必须为 0 至 50 毫秒之间的有限数值"
            }
            Self::BufferLengthMismatch => "缓冲区长度不匹配：输入与输出缓冲区长度必须一致",
            Self::NonFiniteParameter => "参数无效：检测到 NaN 或无穷大数值",
        }
    }
}

impl fmt::Display for DcBlockerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcBlockerNormalization {
    Classic,
    UnityNyquist,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlockerConfig {
    pub sample_rate_hz: f64,
    pub channels: usize,
    pub min_cutoff_hz: f64,
    pub max_cutoff_hz: f64,
    pub cutoff_hz: f64,
    pub normalization: DcBlockerNormalization,
    pub smooth_time_ms: f64,
    pub reset_fade_ms: f64,
    pub bypassed: bool,
}

impl DcBlockerConfig {
    pub fn default_with_rate(sample_rate_hz: f64, channels: usize) -> Result<Self, DcBlockerError> {
        let cfg = Self {
            sample_rate_hz,
            channels,
            min_cutoff_hz: DEFAULT_MIN_CUTOFF_HZ,
            max_cutoff_hz: DEFAULT_MAX_CUTOFF_HZ,
            cutoff_hz: DEFAULT_CUTOFF_HZ,
            normalization: DcBlockerNormalization::UnityNyquist,
            smooth_time_ms: DEFAULT_SMOOTH_TIME_MS,
            reset_fade_ms: DEFAULT_RESET_FADE_MS,
            bypassed: false,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), DcBlockerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DcBlockerError::InvalidSampleRate);
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(DcBlockerError::InvalidChannelCount);
        }
        let nyquist_guard = self.sample_rate_hz * 0.25;
        if !self.min_cutoff_hz.is_finite()
            || !self.max_cutoff_hz.is_finite()
            || self.min_cutoff_hz < 0.1
            || self.min_cutoff_hz > self.max_cutoff_hz
            || self.max_cutoff_hz >= nyquist_guard
        {
            return Err(DcBlockerError::InvalidCutoffRange);
        }
        if !self.cutoff_hz.is_finite() {
            return Err(DcBlockerError::NonFiniteParameter);
        }
        if self.cutoff_hz < self.min_cutoff_hz || self.cutoff_hz > self.max_cutoff_hz {
            return Err(DcBlockerError::InvalidCutoffFrequency);
        }
        if !self.smooth_time_ms.is_finite()
            || self.smooth_time_ms < MIN_SMOOTH_TIME_MS
            || self.smooth_time_ms > MAX_SMOOTH_TIME_MS
        {
            return Err(DcBlockerError::InvalidSmoothingTime);
        }
        if !self.reset_fade_ms.is_finite()
            || self.reset_fade_ms < MIN_RESET_FADE_MS
            || self.reset_fade_ms > MAX_RESET_FADE_MS
        {
            return Err(DcBlockerError::InvalidResetFadeTime);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelTelemetry {
    pub last_dc_estimate: f64,
    pub peak_removed_abs: f64,
    pub processed_samples: u64,
    pub non_finite_input_count: u64,
    pub reset_fade_active: bool,
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    x_prev: f64,
    y_prev: f64,
    dc_estimate: f64,
    peak_removed_abs: f64,
    processed_samples: u64,
    non_finite_input_count: u64,
    fade_remaining: u32,
    fade_total: u32,
}

impl ChannelState {
    const fn cleared() -> Self {
        Self {
            x_prev: 0.0,
            y_prev: 0.0,
            dc_estimate: 0.0,
            peak_removed_abs: 0.0,
            processed_samples: 0,
            non_finite_input_count: 0,
            fade_remaining: 0,
            fade_total: 0,
        }
    }

    fn clear_hard(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
        self.dc_estimate = 0.0;
        self.fade_remaining = 0;
        self.fade_total = 0;
    }

    fn clear_smooth(&mut self, fade_samples: u32) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
        self.dc_estimate = 0.0;
        self.fade_remaining = fade_samples;
        self.fade_total = fade_samples;
    }

    fn next_fade_gain(&mut self) -> f64 {
        if self.fade_remaining == 0 || self.fade_total == 0 {
            return 1.0;
        }
        let elapsed = self.fade_total - self.fade_remaining;
        let t = (elapsed as f64) / (self.fade_total as f64);
        self.fade_remaining -= 1;
        0.5 * (1.0 - cos_f64(core::f64::consts::PI * t))
    }
}

#[derive(Debug, Clone)]
pub struct OnePoleDcBlockerDsp {
    config: DcBlockerConfig,
    current_pole: f64,
    target_pole: f64,
    current_wet: f64,
    target_wet: f64,
    smooth_alpha: f64,
    reset_fade_samples: u32,
    channels: [ChannelState; MAX_CHANNELS],
}

impl OnePoleDcBlockerDsp {
    pub fn max_channels() -> usize {
        MAX_CHANNELS
    }

    pub fn min_pole_coefficient() -> f64 {
        MIN_POLE_COEFF
    }

    pub fn max_pole_coefficient() -> f64 {
        MAX_POLE_COEFF
    }

    pub fn cutoff_to_pole(cutoff_hz: f64, sample_rate_hz: f64) -> Result<f64, DcBlockerError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DcBlockerError::InvalidSampleRate);
        }
        if !cutoff_hz.is_finite() {
            return Err(DcBlockerError::NonFiniteParameter);
        }
        if cutoff_hz <= 0.0 || cutoff_hz >= sample_rate_hz * 0.25 {
            return Err(DcBlockerError::InvalidCutoffFrequency);
        }
        let raw = exp_f64(-TWO_PI * cutoff_hz / sample_rate_hz);
        Ok(raw.clamp(MIN_POLE_COEFF, MAX_POLE_COEFF))
    }

    pub fn pole_to_cutoff(pole: f64, sample_rate_hz: f64) -> Result<f64, DcBlockerError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DcBlockerError::InvalidSampleRate);
        }
        if !pole.is_finite() || pole < MIN_POLE_COEFF || pole > MAX_POLE_COEFF {
            return Err(DcBlockerError::InvalidPoleCoefficient);
        }
        let cutoff = -ln_f64(pole) * sample_rate_hz / TWO_PI;
        Ok(cutoff)
    }

    pub fn new(config: DcBlockerConfig) -> Result<Self, DcBlockerError> {
        config.validate()?;
        let pole = Self::cutoff_to_pole(config.cutoff_hz, config.sample_rate_hz)?;
        let wet = if config.bypassed { 0.0 } else { 1.0 };
        let smooth_alpha = compute_smooth_alpha(config.smooth_time_ms, config.sample_rate_hz);
        let reset_fade_samples = compute_fade_samples(config.reset_fade_ms, config.sample_rate_hz);
        Ok(Self {
            config,
            current_pole: pole,
            target_pole: pole,
            current_wet: wet,
            target_wet: wet,
            smooth_alpha,
            reset_fade_samples,
            channels: [ChannelState::cleared(); MAX_CHANNELS],
        })
    }

    pub fn config(&self) -> DcBlockerConfig {
        self.config
    }

    pub fn current_pole(&self) -> f64 {
        self.current_pole
    }

    pub fn target_pole(&self) -> f64 {
        self.target_pole
    }

    pub fn current_wet(&self) -> f64 {
        self.current_wet
    }

    pub fn target_wet(&self) -> f64 {
        self.target_wet
    }

    pub fn reset_fade_samples(&self) -> u32 {
        self.reset_fade_samples
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), DcBlockerError> {
        if !cutoff_hz.is_finite() {
            return Err(DcBlockerError::NonFiniteParameter);
        }
        if cutoff_hz < self.config.min_cutoff_hz || cutoff_hz > self.config.max_cutoff_hz {
            return Err(DcBlockerError::InvalidCutoffFrequency);
        }
        let pole = Self::cutoff_to_pole(cutoff_hz, self.config.sample_rate_hz)?;
        self.config.cutoff_hz = cutoff_hz;
        self.target_pole = pole;
        if self.smooth_alpha >= 1.0 {
            self.current_pole = pole;
        }
        Ok(())
    }

    pub fn set_pole_coefficient(&mut self, pole: f64) -> Result<(), DcBlockerError> {
        if !pole.is_finite() || pole < MIN_POLE_COEFF || pole > MAX_POLE_COEFF {
            return Err(DcBlockerError::InvalidPoleCoefficient);
        }
        let cutoff = Self::pole_to_cutoff(pole, self.config.sample_rate_hz)?;
        if cutoff < self.config.min_cutoff_hz || cutoff > self.config.max_cutoff_hz {
            return Err(DcBlockerError::InvalidCutoffFrequency);
        }
        self.config.cutoff_hz = cutoff;
        self.target_pole = pole;
        if self.smooth_alpha >= 1.0 {
            self.current_pole = pole;
        }
        Ok(())
    }

    pub fn set_cutoff_range(&mut self, min_hz: f64, max_hz: f64) -> Result<(), DcBlockerError> {
        let nyquist_guard = self.config.sample_rate_hz * 0.25;
        if !min_hz.is_finite()
            || !max_hz.is_finite()
            || min_hz < 0.1
            || min_hz > max_hz
            || max_hz >= nyquist_guard
        {
            return Err(DcBlockerError::InvalidCutoffRange);
        }
        self.config.min_cutoff_hz = min_hz;
        self.config.max_cutoff_hz = max_hz;
        let clamped_cutoff = self.config.cutoff_hz.clamp(min_hz, max_hz);
        self.config.cutoff_hz = clamped_cutoff;
        let pole = Self::cutoff_to_pole(clamped_cutoff, self.config.sample_rate_hz)?;
        self.target_pole = pole;
        if self.smooth_alpha >= 1.0 {
            self.current_pole = pole;
        }
        Ok(())
    }

    pub fn set_normalization(&mut self, normalization: DcBlockerNormalization) {
        self.config.normalization = normalization;
    }

    pub fn set_smooth_time_ms(&mut self, smooth_time_ms: f64) -> Result<(), DcBlockerError> {
        if !smooth_time_ms.is_finite()
            || smooth_time_ms < MIN_SMOOTH_TIME_MS
            || smooth_time_ms > MAX_SMOOTH_TIME_MS
        {
            return Err(DcBlockerError::InvalidSmoothingTime);
        }
        self.config.smooth_time_ms = smooth_time_ms;
        self.smooth_alpha = compute_smooth_alpha(smooth_time_ms, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_reset_fade_ms(&mut self, reset_fade_ms: f64) -> Result<(), DcBlockerError> {
        if !reset_fade_ms.is_finite()
            || reset_fade_ms < MIN_RESET_FADE_MS
            || reset_fade_ms > MAX_RESET_FADE_MS
        {
            return Err(DcBlockerError::InvalidResetFadeTime);
        }
        self.config.reset_fade_ms = reset_fade_ms;
        self.reset_fade_samples = compute_fade_samples(reset_fade_ms, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
        self.target_wet = if bypassed { 0.0 } else { 1.0 };
        if self.smooth_alpha >= 1.0 {
            self.current_wet = self.target_wet;
        }
    }

    pub fn snap_smoothing(&mut self) {
        self.current_pole = self.target_pole;
        self.current_wet = self.target_wet;
    }

    pub fn reset_channel(&mut self, channel: usize) -> Result<(), DcBlockerError> {
        self.ensure_channel(channel)?;
        self.channels[channel].clear_hard();
        Ok(())
    }

    pub fn reset_channel_smooth(&mut self, channel: usize) -> Result<(), DcBlockerError> {
        self.ensure_channel(channel)?;
        let fade_samples = self.reset_fade_samples;
        self.channels[channel].clear_smooth(fade_samples);
        Ok(())
    }

    pub fn reset_all(&mut self) {
        let count = self.config.channels;
        for ch in &mut self.channels[..count] {
            ch.clear_hard();
        }
        self.current_pole = self.target_pole;
        self.current_wet = self.target_wet;
    }

    pub fn reset_all_smooth(&mut self) {
        let count = self.config.channels;
        let fade_samples = self.reset_fade_samples;
        for ch in &mut self.channels[..count] {
            ch.clear_smooth(fade_samples);
        }
    }

    pub fn telemetry(&self, channel: usize) -> Result<ChannelTelemetry, DcBlockerError> {
        self.ensure_channel(channel)?;
        let st = &self.channels[channel];
        Ok(ChannelTelemetry {
            last_dc_estimate: st.dc_estimate,
            peak_removed_abs: st.peak_removed_abs,
            processed_samples: st.processed_samples,
            non_finite_input_count: st.non_finite_input_count,
            reset_fade_active: st.fade_remaining > 0,
        })
    }

    pub fn process_sample_f64(
        &mut self,
        channel: usize,
        input: f64,
    ) -> Result<f64, DcBlockerError> {
        self.ensure_channel(channel)?;
        self.advance_smoothing();
        Ok(self.process_channel_inner(channel, input))
    }

    pub fn process_sample_f32(
        &mut self,
        channel: usize,
        input: f32,
    ) -> Result<f32, DcBlockerError> {
        let out = self.process_sample_f64(channel, f64::from(input))?;
        Ok(out as f32)
    }

    pub fn process_block_f64(
        &mut self,
        channel: usize,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), DcBlockerError> {
        self.ensure_channel(channel)?;
        if input.len() != output.len() {
            return Err(DcBlockerError::BufferLengthMismatch);
        }
        for (x, y) in input.iter().zip(output.iter_mut()) {
            self.advance_smoothing();
            *y = self.process_channel_inner(channel, *x);
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        channel: usize,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), DcBlockerError> {
        self.ensure_channel(channel)?;
        if input.len() != output.len() {
            return Err(DcBlockerError::BufferLengthMismatch);
        }
        for (x, y) in input.iter().zip(output.iter_mut()) {
            self.advance_smoothing();
            *y = self.process_channel_inner(channel, f64::from(*x)) as f32;
        }
        Ok(())
    }

    pub fn process_interleaved_f64(&mut self, buffer: &mut [f64]) -> Result<(), DcBlockerError> {
        let ch_count = self.config.channels;
        if !buffer.len().is_multiple_of(ch_count) {
            return Err(DcBlockerError::BufferLengthMismatch);
        }
        let frames = buffer.len() / ch_count;
        for frame in 0..frames {
            self.advance_smoothing();
            let base = frame * ch_count;
            for ch in 0..ch_count {
                let idx = base + ch;
                buffer[idx] = self.process_channel_inner(ch, buffer[idx]);
            }
        }
        Ok(())
    }

    pub fn process_interleaved_f32(&mut self, buffer: &mut [f32]) -> Result<(), DcBlockerError> {
        let ch_count = self.config.channels;
        if !buffer.len().is_multiple_of(ch_count) {
            return Err(DcBlockerError::BufferLengthMismatch);
        }
        let frames = buffer.len() / ch_count;
        for frame in 0..frames {
            self.advance_smoothing();
            let base = frame * ch_count;
            for ch in 0..ch_count {
                let idx = base + ch;
                buffer[idx] = self.process_channel_inner(ch, f64::from(buffer[idx])) as f32;
            }
        }
        Ok(())
    }

    fn ensure_channel(&self, channel: usize) -> Result<(), DcBlockerError> {
        if channel >= self.config.channels {
            return Err(DcBlockerError::ChannelIndexOutOfRange);
        }
        Ok(())
    }

    fn advance_smoothing(&mut self) {
        let alpha = self.smooth_alpha;
        let dp = self.target_pole - self.current_pole;
        if dp.abs() <= 1.0e-12 || alpha >= 1.0 {
            self.current_pole = self.target_pole;
        } else {
            self.current_pole += alpha * dp;
        }
        self.current_pole = self.current_pole.clamp(MIN_POLE_COEFF, MAX_POLE_COEFF);

        let dw = self.target_wet - self.current_wet;
        if dw.abs() <= 1.0e-12 || alpha >= 1.0 {
            self.current_wet = self.target_wet;
        } else {
            self.current_wet += alpha * dw;
        }
        self.current_wet = self.current_wet.clamp(0.0, 1.0);
    }

    fn process_channel_inner(&mut self, channel: usize, raw_input: f64) -> f64 {
        let pole = self.current_pole;
        let wet = self.current_wet;
        let norm_gain = match self.config.normalization {
            DcBlockerNormalization::Classic => 1.0,
            DcBlockerNormalization::UnityNyquist => 0.5 * (1.0 + pole),
        };
        let st = &mut self.channels[channel];
        let x = if raw_input.is_finite() {
            flush_denormal(raw_input)
        } else {
            st.non_finite_input_count = st.non_finite_input_count.saturating_add(1);
            0.0
        };

        let y_raw = flush_denormal((x - st.x_prev) + pole * st.y_prev);
        st.x_prev = x;
        st.y_prev = y_raw;

        let y_norm = if y_raw.is_finite() {
            flush_denormal(y_raw * norm_gain)
        } else {
            st.x_prev = 0.0;
            st.y_prev = 0.0;
            0.0
        };

        let fade = st.next_fade_gain();
        let wet_out = y_norm * fade;
        let blended = flush_denormal(x + wet * (wet_out - x));

        let removed = flush_denormal(x - y_norm);
        st.dc_estimate = removed;
        let removed_abs = removed.abs();
        if removed_abs > st.peak_removed_abs {
            st.peak_removed_abs = removed_abs;
        }
        st.processed_samples = st.processed_samples.saturating_add(1);

        if blended.is_finite() { blended } else { 0.0 }
    }
}

fn flush_denormal(v: f64) -> f64 {
    if v.abs() < DENORMAL_THRESHOLD { 0.0 } else { v }
}

fn compute_smooth_alpha(smooth_time_ms: f64, sample_rate_hz: f64) -> f64 {
    if smooth_time_ms <= 0.0 {
        return 1.0;
    }
    let samples = (smooth_time_ms * 0.001) * sample_rate_hz;
    if samples <= 1.0 {
        return 1.0;
    }
    let alpha = 1.0 - exp_f64(-1.0 / samples);
    alpha.clamp(0.0, 1.0)
}

fn compute_fade_samples(fade_ms: f64, sample_rate_hz: f64) -> u32 {
    if fade_ms <= 0.0 {
        return 0;
    }
    let raw = (fade_ms * 0.001) * sample_rate_hz;
    if !raw.is_finite() || raw < 1.0 {
        0
    } else if raw > (u32::MAX as f64) {
        u32::MAX
    } else {
        raw as u32
    }
}

fn exp_f64(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x <= -745.0 {
        return 0.0;
    }
    if x >= 709.0 {
        return f64::INFINITY;
    }
    let ln2 = core::f64::consts::LN_2;
    let k = floor_f64(x / ln2 + 0.5);
    let r = x - k * ln2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1.0;
    while n <= 16.0 {
        term *= r / n;
        sum += term;
        if term.abs() < 1.0e-16 {
            break;
        }
        n += 1.0;
    }
    scale_pow2(sum, k as i32)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NAN;
    }
    let mut m = x;
    let mut k: i32 = 0;
    while m >= 2.0 {
        m *= 0.5;
        k += 1;
    }
    while m < 0.5 {
        m *= 2.0;
        k -= 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut n = 3.0;
    while n <= 41.0 {
        term *= y2;
        let add = term / n;
        sum += add;
        if add.abs() < 1.0e-16 {
            break;
        }
        n += 2.0;
    }
    2.0 * sum + (k as f64) * core::f64::consts::LN_2
}

fn cos_f64(x: f64) -> f64 {
    let pi = core::f64::consts::PI;
    let mut r = x % TWO_PI;
    if r > pi {
        r -= TWO_PI;
    } else if r < -pi {
        r += TWO_PI;
    }
    let r2 = r * r;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1.0;
    while n <= 12.0 {
        term *= -r2 / ((2.0 * n - 1.0) * (2.0 * n));
        sum += term;
        if term.abs() < 1.0e-16 {
            break;
        }
        n += 1.0;
    }
    sum
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    if (i as f64) > x {
        (i - 1) as f64
    } else {
        i as f64
    }
}

fn scale_pow2(mut value: f64, exp: i32) -> f64 {
    if exp > 0 {
        let mut remaining = exp;
        while remaining > 0 {
            let step = remaining.min(16);
            value *= (1_u32 << (step as u32)) as f64;
            remaining -= step;
        }
    } else if exp < 0 {
        let mut remaining = -exp;
        while remaining > 0 {
            let step = remaining.min(16);
            value /= (1_u32 << (step as u32)) as f64;
            remaining -= step;
        }
    }
    value
}

#[cfg(test)]
mod tests;
