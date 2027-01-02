#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_CHANNELS: usize = 8;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_THRESHOLD: f64 = 0.05;
const MAX_THRESHOLD: f64 = 1.0;
const MIN_CEILING: f64 = 0.05;
const MAX_CEILING: f64 = 2.0;
const MIN_DC_CUTOFF_HZ: f64 = 1.0;
const MAX_DC_CUTOFF_HZ: f64 = 100.0;
const MAX_BIAS: f64 = 0.5;
const PI_F64: f64 = core::f64::consts::PI;
const LN2_F64: f64 = core::f64::consts::LN_2;
const LN10_OVER_20: f64 = 0.115_129_254_649_702_29;
const TWENTY_OVER_LN10: f64 = 8.685_889_638_065_035;
const EPS: f64 = 1.0e-12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipCurveMode {
    Tanh,
    CubicKnee,
    HybridBlend,
}

impl ClipCurveMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Tanh => "双曲正切软削波",
            Self::CubicKnee => "三次多项式膝部软削波",
            Self::HybridBlend => "双曲与三次混合膝部削波",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OversampleFactor {
    X1,
    X2,
    X4,
}

impl OversampleFactor {
    pub fn ratio(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::X1 => "一倍无过采样",
            Self::X2 => "二倍过采样",
            Self::X4 => "四倍过采样",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoftClipperError {
    InvalidSampleRate,
    InvalidChannelCount,
    InvalidDriveDb,
    InvalidTrimDb,
    InvalidThreshold,
    InvalidKneeWidth,
    InvalidCeiling,
    InvalidBlend,
    InvalidBias,
    InvalidDryWet,
    InvalidDcCutoffHz,
    FrameChannelMismatch,
}

impl SoftClipperError {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidChannelCount => "声道数量无效，必须在 1 至 8 之间",
            Self::InvalidDriveDb => "驱动增益无效，必须在 -24 dB 至 36 dB 之间且为有限值",
            Self::InvalidTrimDb => "输出微调增益无效，必须在 -24 dB 至 24 dB 之间且为有限值",
            Self::InvalidThreshold => "削波阈值无效，必须在 0.05 至 1.0 之间且为有限值",
            Self::InvalidKneeWidth => "膝部宽度无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidCeiling => "输出上限无效，必须在 0.05 至 2.0 之间且为有限值",
            Self::InvalidBlend => "曲线混合比无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidBias => "非对称偏置无效，必须在 -0.5 至 0.5 之间且为有限值",
            Self::InvalidDryWet => "干湿比无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidDcCutoffHz => "直流抑制截止频率无效，必须在 1 Hz 至 100 Hz 之间且为有限值",
            Self::FrameChannelMismatch => "音频缓冲长度与声道数量不匹配",
        }
    }
}

impl fmt::Display for SoftClipperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoftClipperConfig {
    pub sample_rate_hz: f64,
    pub channels: usize,
    pub mode: ClipCurveMode,
    pub oversample: OversampleFactor,
    pub drive_db: f64,
    pub threshold: f64,
    pub knee_width: f64,
    pub ceiling: f64,
    pub curve_blend: f64,
    pub bias: f64,
    pub trim_db: f64,
    pub dry_wet: f64,
    pub dc_block_enabled: bool,
    pub dc_cutoff_hz: f64,
}

impl Default for SoftClipperConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            channels: 2,
            mode: ClipCurveMode::HybridBlend,
            oversample: OversampleFactor::X2,
            drive_db: 0.0,
            threshold: 0.75,
            knee_width: 0.25,
            ceiling: 1.0,
            curve_blend: 0.5,
            bias: 0.0,
            trim_db: 0.0,
            dry_wet: 1.0,
            dc_block_enabled: true,
            dc_cutoff_hz: 15.0,
        }
    }
}

impl SoftClipperConfig {
    pub fn validate(&self) -> Result<(), SoftClipperError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE
            || self.sample_rate_hz > MAX_SAMPLE_RATE
        {
            return Err(SoftClipperError::InvalidSampleRate);
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(SoftClipperError::InvalidChannelCount);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(SoftClipperError::InvalidDriveDb);
        }
        if !self.trim_db.is_finite() || self.trim_db < MIN_TRIM_DB || self.trim_db > MAX_TRIM_DB {
            return Err(SoftClipperError::InvalidTrimDb);
        }
        if !self.threshold.is_finite()
            || self.threshold < MIN_THRESHOLD
            || self.threshold > MAX_THRESHOLD
        {
            return Err(SoftClipperError::InvalidThreshold);
        }
        if !self.knee_width.is_finite() || self.knee_width < 0.0 || self.knee_width > 1.0 {
            return Err(SoftClipperError::InvalidKneeWidth);
        }
        if !self.ceiling.is_finite() || self.ceiling < MIN_CEILING || self.ceiling > MAX_CEILING {
            return Err(SoftClipperError::InvalidCeiling);
        }
        if !self.curve_blend.is_finite() || self.curve_blend < 0.0 || self.curve_blend > 1.0 {
            return Err(SoftClipperError::InvalidBlend);
        }
        if !self.bias.is_finite() || abs_f64(self.bias) > MAX_BIAS {
            return Err(SoftClipperError::InvalidBias);
        }
        if !self.dry_wet.is_finite() || self.dry_wet < 0.0 || self.dry_wet > 1.0 {
            return Err(SoftClipperError::InvalidDryWet);
        }
        if !self.dc_cutoff_hz.is_finite()
            || self.dc_cutoff_hz < MIN_DC_CUTOFF_HZ
            || self.dc_cutoff_hz > MAX_DC_CUTOFF_HZ
        {
            return Err(SoftClipperError::InvalidDcCutoffHz);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoftClipperTelemetry {
    pub peak_in: f64,
    pub peak_out: f64,
    pub gain_reduction_db: f64,
    pub dc_estimate: f64,
    pub clipped_samples: u64,
    pub processed_samples: u64,
    pub finite_sanitized_count: u64,
}

impl Default for SoftClipperTelemetry {
    fn default() -> Self {
        Self {
            peak_in: 0.0,
            peak_out: 0.0,
            gain_reduction_db: 0.0,
            dc_estimate: 0.0,
            clipped_samples: 0,
            processed_samples: 0,
            finite_sanitized_count: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlockerState {
    x_prev: f64,
    y_prev: f64,
    dc_ema: f64,
}

impl Default for DcBlockerState {
    fn default() -> Self {
        Self {
            x_prev: 0.0,
            y_prev: 0.0,
            dc_ema: 0.0,
        }
    }
}

impl DcBlockerState {
    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
        self.dc_ema = 0.0;
    }

    fn process(&mut self, input: f64, pole_r: f64, ema_coeff: f64) -> f64 {
        let y = input - self.x_prev + pole_r * self.y_prev;
        let safe_y = if y.is_finite() { y } else { 0.0 };
        self.x_prev = input;
        self.y_prev = safe_y;
        self.dc_ema = ema_coeff * self.dc_ema + (1.0 - ema_coeff) * (input - safe_y);
        safe_y
    }
}

#[derive(Clone, Copy, Debug)]
struct ChannelOversampleState {
    prev_in_1: f64,
    prev_in_2: f64,
    hist_down_stage1: [f64; 4],
    hist_down_stage2: [f64; 4],
}

impl Default for ChannelOversampleState {
    fn default() -> Self {
        Self {
            prev_in_1: 0.0,
            prev_in_2: 0.0,
            hist_down_stage1: [0.0; 4],
            hist_down_stage2: [0.0; 4],
        }
    }
}

impl ChannelOversampleState {
    fn reset(&mut self) {
        self.prev_in_1 = 0.0;
        self.prev_in_2 = 0.0;
        self.hist_down_stage1 = [0.0; 4];
        self.hist_down_stage2 = [0.0; 4];
    }

    fn downsample_2x_stage1(&mut self, s0: f64, s1: f64) -> f64 {
        let h0 = self.hist_down_stage1[0];
        let h1 = self.hist_down_stage1[1];
        let h2 = self.hist_down_stage1[2];
        let out = 0.0625 * h0 + 0.25 * h1 + 0.375 * h2 + 0.25 * s0 + 0.0625 * s1;
        self.hist_down_stage1[0] = h2;
        self.hist_down_stage1[1] = s0;
        self.hist_down_stage1[2] = s1;
        self.hist_down_stage1[3] = out;
        out
    }

    fn downsample_2x_stage2(&mut self, s0: f64, s1: f64) -> f64 {
        let h0 = self.hist_down_stage2[0];
        let h1 = self.hist_down_stage2[1];
        let h2 = self.hist_down_stage2[2];
        let out = 0.0625 * h0 + 0.25 * h1 + 0.375 * h2 + 0.25 * s0 + 0.0625 * s1;
        self.hist_down_stage2[0] = h2;
        self.hist_down_stage2[1] = s0;
        self.hist_down_stage2[2] = s1;
        self.hist_down_stage2[3] = out;
        out
    }
}

#[derive(Clone, Debug)]
pub struct MixSoftClipperDsp {
    config: SoftClipperConfig,
    drive_gain: f64,
    trim_gain: f64,
    dc_pole_r: f64,
    dc_ema_coeff: f64,
    dc_states: [DcBlockerState; MAX_CHANNELS],
    os_states: [ChannelOversampleState; MAX_CHANNELS],
    telemetry: SoftClipperTelemetry,
}

impl MixSoftClipperDsp {
    pub fn new(config: SoftClipperConfig) -> Result<Self, SoftClipperError> {
        config.validate()?;
        let mut instance = Self {
            config,
            drive_gain: 1.0,
            trim_gain: 1.0,
            dc_pole_r: 0.998,
            dc_ema_coeff: 0.995,
            dc_states: [DcBlockerState::default(); MAX_CHANNELS],
            os_states: [ChannelOversampleState::default(); MAX_CHANNELS],
            telemetry: SoftClipperTelemetry::default(),
        };
        instance.recompute_coefficients();
        Ok(instance)
    }

    pub fn config(&self) -> SoftClipperConfig {
        self.config
    }

    pub fn set_config(&mut self, config: SoftClipperConfig) -> Result<(), SoftClipperError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn telemetry(&self) -> SoftClipperTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        for state in &mut self.dc_states {
            state.reset();
        }
        for state in &mut self.os_states {
            state.reset();
        }
        self.telemetry = SoftClipperTelemetry::default();
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = SoftClipperTelemetry::default();
    }

    fn recompute_coefficients(&mut self) {
        self.drive_gain = db_to_linear(self.config.drive_db);
        self.trim_gain = db_to_linear(self.config.trim_db);
        let omega = 2.0 * PI_F64 * self.config.dc_cutoff_hz / self.config.sample_rate_hz;
        let pole = exp_core(-omega);
        self.dc_pole_r = clamp_f64(pole, 0.9, 0.9999);
        let ema_tau = 2.0 * PI_F64 * 5.0 / self.config.sample_rate_hz;
        self.dc_ema_coeff = clamp_f64(exp_core(-ema_tau), 0.9, 0.9999);
    }

    fn shape_sample(&self, x: f64) -> f64 {
        let driven = x * self.drive_gain + self.config.bias;
        let shaped = match self.config.mode {
            ClipCurveMode::Tanh => {
                soft_clip_tanh(driven, self.config.threshold, self.config.ceiling)
            }
            ClipCurveMode::CubicKnee => soft_clip_cubic_knee(
                driven,
                self.config.threshold,
                self.config.knee_width,
                self.config.ceiling,
            ),
            ClipCurveMode::HybridBlend => {
                let t = soft_clip_tanh(driven, self.config.threshold, self.config.ceiling);
                let c = soft_clip_cubic_knee(
                    driven,
                    self.config.threshold,
                    self.config.knee_width,
                    self.config.ceiling,
                );
                let w = self.config.curve_blend;
                (1.0 - w) * t + w * c
            }
        };
        if shaped.is_finite() {
            clamp_f64(shaped, -self.config.ceiling, self.config.ceiling)
        } else {
            0.0
        }
    }

    pub fn process_sample(&mut self, channel: usize, input: f64) -> f64 {
        let ch = if channel < MAX_CHANNELS { channel } else { 0 };
        let clean_in = if input.is_finite() {
            input
        } else {
            self.telemetry.finite_sanitized_count =
                self.telemetry.finite_sanitized_count.saturating_add(1);
            0.0
        };

        let dry_abs = abs_f64(clean_in);
        if dry_abs > self.telemetry.peak_in {
            self.telemetry.peak_in = dry_abs;
        }

        let wet_raw = match self.config.oversample {
            OversampleFactor::X1 => self.shape_sample(clean_in),
            OversampleFactor::X2 => {
                let prev = self.os_states[ch].prev_in_1;
                self.os_states[ch].prev_in_1 = clean_in;
                let mid = 0.5 * (prev + clean_in);
                let s0 = self.shape_sample(mid);
                let s1 = self.shape_sample(clean_in);
                self.os_states[ch].downsample_2x_stage1(s0, s1)
            }
            OversampleFactor::X4 => {
                let prev = self.os_states[ch].prev_in_2;
                self.os_states[ch].prev_in_2 = clean_in;
                let q1 = 0.75 * prev + 0.25 * clean_in;
                let q2 = 0.50 * prev + 0.50 * clean_in;
                let q3 = 0.25 * prev + 0.75 * clean_in;
                let y0 = self.shape_sample(q1);
                let y1 = self.shape_sample(q2);
                let y2 = self.shape_sample(q3);
                let y3 = self.shape_sample(clean_in);
                let d0 = self.os_states[ch].downsample_2x_stage1(y0, y1);
                let d1 = self.os_states[ch].downsample_2x_stage1(y2, y3);
                self.os_states[ch].downsample_2x_stage2(d0, d1)
            }
        };

        let dc_filtered = if self.config.dc_block_enabled {
            self.dc_states[ch].process(wet_raw, self.dc_pole_r, self.dc_ema_coeff)
        } else {
            let dc_est = wet_raw;
            self.dc_states[ch].dc_ema =
                self.dc_ema_coeff * self.dc_states[ch].dc_ema + (1.0 - self.dc_ema_coeff) * dc_est;
            wet_raw
        };

        let trimmed = dc_filtered * self.trim_gain;
        let mixed = (1.0 - self.config.dry_wet) * clean_in + self.config.dry_wet * trimmed;
        let final_out = if mixed.is_finite() { mixed } else { 0.0 };

        let out_abs = abs_f64(final_abs_safe(final_out));
        if out_abs > self.telemetry.peak_out {
            self.telemetry.peak_out = out_abs;
        }

        let driven_abs = abs_f64(clean_in * self.drive_gain + self.config.bias);
        if driven_abs > self.config.threshold {
            self.telemetry.clipped_samples = self.telemetry.clipped_samples.saturating_add(1);
        }
        self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);

        let ratio = if driven_abs > EPS && out_abs > EPS {
            out_abs / (driven_abs * self.trim_gain).max(EPS)
        } else {
            1.0
        };
        let gr_db = if ratio < 1.0 {
            -linear_to_db(ratio)
        } else {
            0.0
        };
        if gr_db > self.telemetry.gain_reduction_db {
            self.telemetry.gain_reduction_db = gr_db;
        }

        self.telemetry.dc_estimate = self.dc_states[ch].dc_ema;
        final_out
    }

    pub fn process_interleaved(&mut self, buffer: &mut [f64]) -> Result<(), SoftClipperError> {
        let ch_count = self.config.channels;
        if buffer.len() % ch_count != 0 {
            return Err(SoftClipperError::FrameChannelMismatch);
        }
        let mut idx = 0usize;
        while idx < buffer.len() {
            let mut ch = 0usize;
            while ch < ch_count {
                let sample = buffer[idx + ch];
                buffer[idx + ch] = self.process_sample(ch, sample);
                ch += 1;
            }
            idx += ch_count;
        }
        Ok(())
    }

    pub fn process_interleaved_f32(&mut self, buffer: &mut [f32]) -> Result<(), SoftClipperError> {
        let ch_count = self.config.channels;
        if buffer.len() % ch_count != 0 {
            return Err(SoftClipperError::FrameChannelMismatch);
        }
        let mut idx = 0usize;
        while idx < buffer.len() {
            let mut ch = 0usize;
            while ch < ch_count {
                let sample = f64::from(buffer[idx + ch]);
                buffer[idx + ch] = self.process_sample(ch, sample) as f32;
                ch += 1;
            }
            idx += ch_count;
        }
        Ok(())
    }
}

pub fn soft_clip_tanh(x: f64, threshold: f64, ceiling: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let t = clamp_f64(threshold, MIN_THRESHOLD, MAX_THRESHOLD);
    let c = clamp_f64(ceiling, MIN_CEILING, MAX_CEILING);
    let scaled = x / t;
    let shaped = c * tanh_core(scaled);
    clamp_f64(shaped, -c, c)
}

pub fn soft_clip_cubic_knee(x: f64, threshold: f64, knee_width: f64, ceiling: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let t = clamp_f64(threshold, MIN_THRESHOLD, MAX_THRESHOLD);
    let c = clamp_f64(ceiling, MIN_CEILING, MAX_CEILING);
    let eff_t = t.min(c);
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = abs_f64(x);
    let max_knee = 2.0 * (c - eff_t).max(0.0) + 0.5 * eff_t;
    let k = clamp_f64(knee_width, 0.0, 1.0).min(max_knee.max(0.0));
    let k_start = (eff_t - 0.5 * k).max(0.0);
    let k_end = k_start + k;

    let mag = if k <= EPS {
        ax.min(c)
    } else if ax <= k_start {
        ax
    } else if ax >= k_end {
        let excess = (ax - k_end) / (c.max(EPS));
        let tail = k_start + 0.5 * k + (c - (k_start + 0.5 * k)).max(0.0) * tanh_core(excess);
        tail.min(c)
    } else {
        let u = (ax - k_start) / k;
        let p0 = k_start;
        let p1 = (k_start + 0.5 * k).min(c);
        let m0 = k;
        let m1 = 0.0;
        let u2 = u * u;
        let u3 = u2 * u;
        let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
        let h10 = u3 - 2.0 * u2 + u;
        let h01 = -2.0 * u3 + 3.0 * u2;
        let h11 = u3 - u2;
        (h00 * p0 + h10 * m0 + h01 * p1 + h11 * m1).min(c)
    };
    sign * clamp_f64(mag, 0.0, c)
}

pub fn tanh_core(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    if x >= 0.0 {
        let e2 = exp_core(-2.0 * x);
        (1.0 - e2) / (1.0 + e2)
    } else {
        let e2 = exp_core(2.0 * x);
        (e2 - 1.0) / (e2 + 1.0)
    }
}

fn exp_core(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 700.0 {
        return 1.0e304;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_float = floor_f64(x / LN2_F64 + 0.5);
    let r = x - k_float * LN2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1usize;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let mut k = k_float as i32;
    let mut scale = 1.0;
    if k >= 0 {
        while k > 0 {
            scale *= 2.0;
            k -= 1;
        }
        sum * scale
    } else {
        while k < 0 {
            scale *= 0.5;
            k += 1;
        }
        sum * scale
    }
}

fn ln_core(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -80.0;
    }
    let mut v = x;
    let mut k = 0i32;
    while v >= 2.0 {
        v *= 0.5;
        k += 1;
    }
    while v < 1.0 {
        v *= 2.0;
        k -= 1;
    }
    let t = (v - 1.0) / (v + 1.0);
    let t2 = t * t;
    let mut pow = t;
    let mut sum = 0.0;
    let mut n = 0usize;
    while n < 12 {
        sum += pow / ((2 * n + 1) as f64);
        pow *= t2;
        n += 1;
    }
    2.0 * sum + (k as f64) * LN2_F64
}

fn db_to_linear(db: f64) -> f64 {
    exp_core(db * LN10_OVER_20)
}

fn linear_to_db(lin: f64) -> f64 {
    if lin <= EPS {
        -120.0
    } else {
        TWENTY_OVER_LN10 * ln_core(lin)
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn final_abs_safe(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn floor_f64(x: f64) -> f64 {
    let truncated = x as i64;
    let tf = truncated as f64;
    if tf > x { tf - 1.0 } else { tf }
}

#[cfg(test)]
mod tests;
