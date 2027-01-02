#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_DELAY_SAMPLES: usize = 8192;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MAX_DELAY_MS: f32 = 35.0;
const MIN_CROSSOVER_HZ: f32 = 40.0;
const MAX_CROSSOVER_HZ: f32 = 500.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 12.0;
const TWO_PI: f32 = 6.283_185_5;
const LN_10_OVER_20: f32 = 0.115_129_255;
const POLARITY_FLIP_ENTER: f32 = -0.45;
const POLARITY_FLIP_EXIT: f32 = -0.15;
const POLARITY_SLEW_ALPHA: f32 = 0.008;
const ANALYSIS_ALPHA: f32 = 0.015;
const SUPPRESSION_ATTACK: f32 = 0.04;
const SUPPRESSION_RELEASE: f32 = 0.006;
const MONO_RETENTION_THRESHOLD: f32 = 0.78;
const ALLPASS_COEFF: f32 = 0.38;
const EPSILON: f32 = 1.0e-12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HaasError {
    InvalidSampleRate,
    InvalidDelayMs,
    InvalidPan,
    InvalidStrength,
    InvalidGainDb,
    InvalidCrossoverHz,
    InvalidWetMix,
    NonFiniteInput,
    FrameLengthMismatch,
}

impl HaasError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidDelayMs => "哈斯延迟时间超出范围，必须在 0.0 ms 至 35.0 ms 之间",
            Self::InvalidPan => "声像偏移超出范围，必须在 -1.0 至 1.0 之间",
            Self::InvalidStrength => "单声道梳状抑制强度超出范围，必须在 0.0 至 1.0 之间",
            Self::InvalidGainDb => "电平补偿增益超出范围，必须在 -24.0 dB 至 12.0 dB 之间",
            Self::InvalidCrossoverHz => "低频单声道保护分频点无效，必须在 40.0 Hz 至 500.0 Hz 之间",
            Self::InvalidWetMix => "干湿混合比例超出范围，必须在 0.0 至 1.0 之间",
            Self::NonFiniteInput => "输入参数或音频采样包含非有限数值",
            Self::FrameLengthMismatch => "左右声道缓冲长度不一致",
        }
    }
}

impl fmt::Display for HaasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HaasPrecedenceConfig {
    pub sample_rate_hz: f32,
    pub delay_ms: f32,
    pub pan: f32,
    pub polarity_protect: bool,
    pub mono_comb_suppress: f32,
    pub low_end_mono_hz: f32,
    pub wet_mix: f32,
    pub level_comp_db: f32,
}

impl Default for HaasPrecedenceConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            delay_ms: 12.0,
            pan: 0.0,
            polarity_protect: true,
            mono_comb_suppress: 0.65,
            low_end_mono_hz: 120.0,
            wet_mix: 1.0,
            level_comp_db: 0.0,
        }
    }
}

impl HaasPrecedenceConfig {
    pub fn validate(&self) -> Result<(), HaasError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(HaasError::InvalidSampleRate);
        }
        if !self.delay_ms.is_finite() || self.delay_ms < 0.0 || self.delay_ms > MAX_DELAY_MS {
            return Err(HaasError::InvalidDelayMs);
        }
        if !self.pan.is_finite() || self.pan < -1.0 || self.pan > 1.0 {
            return Err(HaasError::InvalidPan);
        }
        if !self.mono_comb_suppress.is_finite()
            || self.mono_comb_suppress < 0.0
            || self.mono_comb_suppress > 1.0
        {
            return Err(HaasError::InvalidStrength);
        }
        if !self.low_end_mono_hz.is_finite()
            || self.low_end_mono_hz < MIN_CROSSOVER_HZ
            || self.low_end_mono_hz > MAX_CROSSOVER_HZ
        {
            return Err(HaasError::InvalidCrossoverHz);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(HaasError::InvalidWetMix);
        }
        if !self.level_comp_db.is_finite()
            || self.level_comp_db < MIN_GAIN_DB
            || self.level_comp_db > MAX_GAIN_DB
        {
            return Err(HaasError::InvalidGainDb);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HaasDiagnostics {
    pub correlation: f32,
    pub mono_retention_ratio: f32,
    pub comb_suppression_amount: f32,
    pub effective_left_delay_ms: f32,
    pub effective_right_delay_ms: f32,
    pub polarity_inverted_secondary: bool,
    pub leading_channel: i8,
}

impl Default for HaasDiagnostics {
    fn default() -> Self {
        Self {
            correlation: 1.0,
            mono_retention_ratio: 1.0,
            comb_suppression_amount: 0.0,
            effective_left_delay_ms: 0.0,
            effective_right_delay_ms: 0.0,
            polarity_inverted_secondary: false,
            leading_channel: 0,
        }
    }
}

pub struct HaasPrecedenceProcessor {
    left_buf: [f32; MAX_DELAY_SAMPLES],
    right_buf: [f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
    lp_left: f32,
    lp_right: f32,
    ap_x_left: f32,
    ap_y_left: f32,
    ap_x_right: f32,
    ap_y_right: f32,
    corr_xy: f32,
    corr_xx: f32,
    corr_yy: f32,
    mono_energy: f32,
    stereo_energy: f32,
    polarity_sign: f32,
    polarity_flipped: bool,
    suppression_env: f32,
    lp_alpha: f32,
    gain_linear: f32,
    left_delay_samples: f32,
    right_delay_samples: f32,
    config: HaasPrecedenceConfig,
    diagnostics: HaasDiagnostics,
}

impl HaasPrecedenceProcessor {
    pub fn new(config: HaasPrecedenceConfig) -> Result<Self, HaasError> {
        config.validate()?;
        let mut proc = Self {
            left_buf: [0.0; MAX_DELAY_SAMPLES],
            right_buf: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
            lp_left: 0.0,
            lp_right: 0.0,
            ap_x_left: 0.0,
            ap_y_left: 0.0,
            ap_x_right: 0.0,
            ap_y_right: 0.0,
            corr_xy: 0.0,
            corr_xx: EPSILON,
            corr_yy: EPSILON,
            mono_energy: EPSILON,
            stereo_energy: EPSILON,
            polarity_sign: 1.0,
            polarity_flipped: false,
            suppression_env: 0.0,
            lp_alpha: 0.0,
            gain_linear: 1.0,
            left_delay_samples: 0.0,
            right_delay_samples: 0.0,
            config,
            diagnostics: HaasDiagnostics::default(),
        };
        proc.recompute_coeffs();
        Ok(proc)
    }

    pub fn default_48k() -> Self {
        let mut proc = Self {
            left_buf: [0.0; MAX_DELAY_SAMPLES],
            right_buf: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
            lp_left: 0.0,
            lp_right: 0.0,
            ap_x_left: 0.0,
            ap_y_left: 0.0,
            ap_x_right: 0.0,
            ap_y_right: 0.0,
            corr_xy: 0.0,
            corr_xx: EPSILON,
            corr_yy: EPSILON,
            mono_energy: EPSILON,
            stereo_energy: EPSILON,
            polarity_sign: 1.0,
            polarity_flipped: false,
            suppression_env: 0.0,
            lp_alpha: 0.0,
            gain_linear: 1.0,
            left_delay_samples: 0.0,
            right_delay_samples: 0.0,
            config: HaasPrecedenceConfig::default(),
            diagnostics: HaasDiagnostics::default(),
        };
        proc.recompute_coeffs();
        proc
    }

    pub fn config(&self) -> HaasPrecedenceConfig {
        self.config
    }

    pub fn set_config(&mut self, config: HaasPrecedenceConfig) -> Result<(), HaasError> {
        config.validate()?;
        self.config = config;
        self.recompute_coeffs();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left_buf = [0.0; MAX_DELAY_SAMPLES];
        self.right_buf = [0.0; MAX_DELAY_SAMPLES];
        self.write_idx = 0;
        self.lp_left = 0.0;
        self.lp_right = 0.0;
        self.ap_x_left = 0.0;
        self.ap_y_left = 0.0;
        self.ap_x_right = 0.0;
        self.ap_y_right = 0.0;
        self.corr_xy = 0.0;
        self.corr_xx = EPSILON;
        self.corr_yy = EPSILON;
        self.mono_energy = EPSILON;
        self.stereo_energy = EPSILON;
        self.polarity_sign = 1.0;
        self.polarity_flipped = false;
        self.suppression_env = 0.0;
        self.diagnostics.correlation = 1.0;
        self.diagnostics.mono_retention_ratio = 1.0;
        self.diagnostics.comb_suppression_amount = 0.0;
        self.diagnostics.polarity_inverted_secondary = false;
    }

    pub fn diagnostics(&self) -> HaasDiagnostics {
        self.diagnostics
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> Result<(f32, f32), HaasError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(HaasError::NonFiniteInput);
        }

        self.lp_left += self.lp_alpha * (left - self.lp_left);
        self.lp_right += self.lp_alpha * (right - self.lp_right);
        let low_l = self.lp_left;
        let low_r = self.lp_right;
        let high_l = left - low_l;
        let high_r = right - low_r;

        let idx = self.write_idx;
        self.left_buf[idx] = high_l;
        self.right_buf[idx] = high_r;

        let raw_del_l = read_fractional_delay(&self.left_buf, idx, self.left_delay_samples);
        let raw_del_r = read_fractional_delay(&self.right_buf, idx, self.right_delay_samples);
        self.write_idx = (idx + 1) & DELAY_MASK;

        let sec_is_right = self.config.pan <= 0.0;

        self.corr_xy += ANALYSIS_ALPHA * (high_l * high_r - self.corr_xy);
        self.corr_xx += ANALYSIS_ALPHA * (high_l * high_l - self.corr_xx);
        self.corr_yy += ANALYSIS_ALPHA * (high_r * high_r - self.corr_yy);
        let denom = sqrt_f32(self.corr_xx * self.corr_yy + EPSILON);
        let corr = clamp_f32(self.corr_xy / denom, -1.0, 1.0);

        if self.config.polarity_protect {
            if !self.polarity_flipped && corr < POLARITY_FLIP_ENTER {
                self.polarity_flipped = true;
            } else if self.polarity_flipped && corr > POLARITY_FLIP_EXIT {
                self.polarity_flipped = false;
            }
        } else {
            self.polarity_flipped = false;
        }

        let target_sign = if self.polarity_flipped { -1.0 } else { 1.0 };
        self.polarity_sign += POLARITY_SLEW_ALPHA * (target_sign - self.polarity_sign);

        let mut proc_l = raw_del_l;
        let mut proc_r = raw_del_r;
        if sec_is_right {
            proc_r *= self.polarity_sign;
        } else {
            proc_l *= self.polarity_sign;
        }

        let sum_mono = proc_l + proc_r;
        let sum_e = sum_mono * sum_mono;
        let stereo_e = 2.0 * (proc_l * proc_l + proc_r * proc_r);
        self.mono_energy += ANALYSIS_ALPHA * (sum_e - self.mono_energy);
        self.stereo_energy += ANALYSIS_ALPHA * (stereo_e - self.stereo_energy);
        let mono_ratio = clamp_f32(self.mono_energy / (self.stereo_energy + EPSILON), 0.0, 1.0);

        let deficit = if mono_ratio < MONO_RETENTION_THRESHOLD {
            (MONO_RETENTION_THRESHOLD - mono_ratio) / MONO_RETENTION_THRESHOLD
        } else {
            0.0
        };
        let target_supp = clamp_f32(deficit * self.config.mono_comb_suppress, 0.0, 1.0);
        let env_alpha = if target_supp > self.suppression_env {
            SUPPRESSION_ATTACK
        } else {
            SUPPRESSION_RELEASE
        };
        self.suppression_env += env_alpha * (target_supp - self.suppression_env);

        let ap_l = ALLPASS_COEFF * proc_l + self.ap_x_left - ALLPASS_COEFF * self.ap_y_left;
        self.ap_x_left = proc_l;
        self.ap_y_left = ap_l;

        let ap_r = ALLPASS_COEFF * proc_r + self.ap_x_right - ALLPASS_COEFF * self.ap_y_right;
        self.ap_x_right = proc_r;
        self.ap_y_right = ap_r;

        let sup = self.suppression_env;
        let (high_out_l, high_out_r) = if sec_is_right {
            let stabilized_r =
                proc_r * (1.0 - 0.55 * sup) + high_r * (0.40 * sup) + ap_r * (0.15 * sup);
            (proc_l, stabilized_r)
        } else {
            let stabilized_l =
                proc_l * (1.0 - 0.55 * sup) + high_l * (0.40 * sup) + ap_l * (0.15 * sup);
            (stabilized_l, proc_r)
        };

        let low_mono = 0.5 * (low_l + low_r);
        let low_blend = if self.config.delay_ms > 0.0 && abs_f32(self.config.pan) > 0.0 {
            0.5 * self.config.mono_comb_suppress
        } else {
            0.0
        };
        let out_low_l = low_l * (1.0 - low_blend) + low_mono * low_blend;
        let out_low_r = low_r * (1.0 - low_blend) + low_mono * low_blend;

        let wet_l = (out_low_l + high_out_l) * self.gain_linear;
        let wet_r = (out_low_r + high_out_r) * self.gain_linear;
        let mix = self.config.wet_mix;
        let out_l = left * (1.0 - mix) + wet_l * mix;
        let out_r = right * (1.0 - mix) + wet_r * mix;

        self.diagnostics.correlation = corr;
        self.diagnostics.mono_retention_ratio = mono_ratio;
        self.diagnostics.comb_suppression_amount = sup;
        self.diagnostics.polarity_inverted_secondary = self.polarity_flipped;

        Ok((out_l, out_r))
    }

    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) -> Result<(), HaasError> {
        if left.len() != right.len() {
            return Err(HaasError::FrameLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) = self.process_sample(left[i], right[i])?;
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    fn recompute_coeffs(&mut self) {
        let max_buf_delay = (MAX_DELAY_SAMPLES - 2) as f32;
        let full_delay_samples = self.config.delay_ms * 0.001 * self.config.sample_rate_hz;
        let pan_abs = abs_f32(self.config.pan);
        let delayed_samples = clamp_f32(full_delay_samples * pan_abs, 0.0, max_buf_delay);

        if self.config.pan < -1.0e-5 {
            self.left_delay_samples = 0.0;
            self.right_delay_samples = delayed_samples;
            self.diagnostics.leading_channel = -1;
        } else if self.config.pan > 1.0e-5 {
            self.left_delay_samples = delayed_samples;
            self.right_delay_samples = 0.0;
            self.diagnostics.leading_channel = 1;
        } else {
            self.left_delay_samples = 0.0;
            self.right_delay_samples = 0.0;
            self.diagnostics.leading_channel = 0;
        }

        let inv_sr_ms = 1000.0 / self.config.sample_rate_hz;
        self.diagnostics.effective_left_delay_ms = self.left_delay_samples * inv_sr_ms;
        self.diagnostics.effective_right_delay_ms = self.right_delay_samples * inv_sr_ms;

        let x = -TWO_PI * self.config.low_end_mono_hz / self.config.sample_rate_hz;
        self.lp_alpha = clamp_f32(1.0 - exp_f32(x), 0.0001, 0.9999);
        self.gain_linear = db_to_linear(self.config.level_comp_db);
    }
}

fn read_fractional_delay(
    buf: &[f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
    delay_samples: f32,
) -> f32 {
    let clamped = clamp_f32(delay_samples, 0.0, (MAX_DELAY_SAMPLES - 2) as f32);
    let whole = clamped as usize;
    let frac = clamped - (whole as f32);
    let i0 = (write_idx + MAX_DELAY_SAMPLES - whole) & DELAY_MASK;
    let i1 = (i0 + MAX_DELAY_SAMPLES - 1) & DELAY_MASK;
    buf[i0] * (1.0 - frac) + buf[i1] * frac
}

fn clamp_f32(x: f32, min_val: f32, max_val: f32) -> f32 {
    if x < min_val {
        min_val
    } else if x > max_val {
        max_val
    } else {
        x
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = x;
    if y < 1.0 {
        y = 1.0;
    }
    let mut i = 0;
    while i < 10 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn exp_f32(x: f32) -> f32 {
    let clamped = clamp_f32(x, -20.0, 20.0);
    let mut n: i32 = 0;
    let mut r = clamped;
    while r > 0.5 {
        r *= 0.5;
        n += 1;
    }
    while r < -0.5 {
        r *= 0.5;
        n += 1;
    }
    let r2 = r * r;
    let mut poly = 1.0 + r + r2 * 0.5 + (r2 * r) * 0.166_666_67 + (r2 * r2) * 0.041_666_668;
    let mut i = 0;
    while i < n {
        poly *= poly;
        i += 1;
    }
    poly
}

fn db_to_linear(db: f32) -> f32 {
    exp_f32(db * LN_10_OVER_20)
}

#[cfg(test)]
mod tests;
