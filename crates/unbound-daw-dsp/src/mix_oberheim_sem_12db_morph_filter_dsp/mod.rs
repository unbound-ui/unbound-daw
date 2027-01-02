#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 10.0;
const MAX_CUTOFF_NYQUIST_RATIO: f64 = 0.45;
const MIN_RESONANCE: f64 = 0.0;
const MAX_RESONANCE: f64 = 1.25;
const MIN_MORPH: f64 = 0.0;
const MAX_MORPH: f64 = 1.0;
const MIN_DRIVE: f64 = 0.1;
const MAX_DRIVE: f64 = 8.0;
const MIN_MIX: f64 = 0.0;
const MAX_MIX: f64 = 1.0;
const MIN_SMOOTHING_MS: f64 = 0.0;
const MAX_SMOOTHING_MS: f64 = 200.0;
const MAX_STATE_MAGNITUDE: f64 = 6.0;
const SELF_OSC_THRESHOLD: f64 = 0.96;
const DENORMAL_GUARD: f64 = 1.0e-20;

#[inline]
fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

#[inline]
fn soft_clip_tanh(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 4.97 {
        return 1.0;
    }
    if x <= -4.97 {
        return -1.0;
    }
    let x2 = x * x;
    let num = x * (135_135.0 + x2 * (17_325.0 + x2 * (378.0 + x2)));
    let den = 135_135.0 + x2 * (62_370.0 + x2 * (3_150.0 + x2 * 28.0));
    num / den
}

#[inline]
fn sin_taylor_reduced(x: f64) -> f64 {
    let x2 = x * x;
    let t1 = x;
    let t2 = t1 * (-x2 / 6.0);
    let t3 = t2 * (-x2 / 20.0);
    let t4 = t3 * (-x2 / 42.0);
    let t5 = t4 * (-x2 / 72.0);
    let t6 = t5 * (-x2 / 110.0);
    t1 + t2 + t3 + t4 + t5 + t6
}

#[inline]
fn cos_taylor_reduced(x: f64) -> f64 {
    let x2 = x * x;
    let t1 = 1.0;
    let t2 = t1 * (-x2 / 2.0);
    let t3 = t2 * (-x2 / 12.0);
    let t4 = t3 * (-x2 / 30.0);
    let t5 = t4 * (-x2 / 56.0);
    let t6 = t5 * (-x2 / 90.0);
    t1 + t2 + t3 + t4 + t5 + t6
}

#[inline]
fn tan_half_nyquist(angle: f64) -> f64 {
    let clamped = angle.clamp(1.0e-5, PI * 0.48);
    if clamped <= PI * 0.25 {
        let s = sin_taylor_reduced(clamped);
        let c = cos_taylor_reduced(clamped);
        s / c.max(1.0e-9)
    } else {
        let comp = PI * 0.5 - clamped;
        let s = sin_taylor_reduced(comp);
        let c = cos_taylor_reduced(comp);
        c / s.max(1.0e-9)
    }
}

#[inline]
fn sqrt_newton(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut idx = 0_u8;
    while idx < 18 {
        guess = 0.5 * (guess + x / guess);
        idx += 1;
    }
    guess
}

#[inline]
fn exp_approx(x: f64) -> f64 {
    let clamped = x.clamp(-20.0, 20.0);
    let mut scaled = clamped;
    let mut shifts = 0_u32;
    while abs_f64(scaled) > 0.5 && shifts < 8 {
        scaled *= 0.5;
        shifts += 1;
    }
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut n = 1_u32;
    while n <= 12 {
        term *= scaled / f64::from(n);
        sum += term;
        n += 1;
    }
    let mut out = sum;
    let mut s = 0_u32;
    while s < shifts {
        out *= out;
        s += 1;
    }
    out
}

#[inline]
fn ln_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -80.0;
    }
    let ln2 = core::f64::consts::LN_2;
    let mut v = x;
    let mut k = 0_i32;
    while v >= 2.0 && k < 1024 {
        v *= 0.5;
        k += 1;
    }
    while v < 0.5 && k > -1024 {
        v *= 2.0;
        k -= 1;
    }
    let y = (v - 1.0) / (v + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut n = 1_u32;
    while n <= 15 {
        term *= y2;
        sum += term / f64::from(2 * n + 1);
        n += 1;
    }
    f64::from(k) * ln2 + 2.0 * sum
}

#[inline]
fn log10_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -120.0;
    }
    ln_approx(x) / core::f64::consts::LN_10
}

#[inline]
fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || abs_f64(value) < DENORMAL_GUARD {
        0.0
    } else {
        value
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemFilterError {
    InvalidSampleRate,
    InvalidCutoffHz,
    InvalidResonance,
    InvalidMorph,
    InvalidDrive,
    InvalidMix,
    InvalidSmoothingMs,
    BufferLengthMismatch,
    NonFiniteInput,
    InvalidFrequencyProbe,
}

impl SemFilterError {
    #[must_use]
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 至 384000 Hz 之间",
            Self::InvalidCutoffHz => "截止频率必须为有限正数且不超过有效采样率奈奎斯特上限",
            Self::InvalidResonance => "谐振度必须为有限数值且位于 0.0 至 1.25 之间",
            Self::InvalidMorph => "形态参数必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidDrive => "驱动增益必须为有限数值且位于 0.1 至 8.0 之间",
            Self::InvalidMix => "干湿混合比必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidSmoothingMs => "参数平滑时间必须为有限数值且位于 0.0 至 200.0 ms 之间",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度必须一致",
            Self::NonFiniteInput => "输入音频采样包含非有限数值",
            Self::InvalidFrequencyProbe => "频响探测频率必须为有限正数且小于奈奎斯特频率",
        }
    }
}

impl fmt::Display for SemFilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for SemFilterError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SemOversampling {
    #[default]
    X1,
    X2,
    X4,
}

impl SemOversampling {
    #[must_use]
    pub fn factor(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    #[must_use]
    pub fn factor_f64(self) -> f64 {
        match self {
            Self::X1 => 1.0,
            Self::X2 => 2.0,
            Self::X4 => 4.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SemFilterMode {
    #[default]
    MorphLpNotchHp,
    LowPass,
    Notch,
    HighPass,
    BandPass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SemFilterParams {
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub morph: f64,
    pub drive: f64,
    pub mix: f64,
    pub smoothing_ms: f64,
    pub mode: SemFilterMode,
}

impl Default for SemFilterParams {
    fn default() -> Self {
        Self {
            cutoff_hz: 1_200.0,
            resonance: 0.25,
            morph: 0.0,
            drive: 1.0,
            mix: 1.0,
            smoothing_ms: 4.0,
            mode: SemFilterMode::MorphLpNotchHp,
        }
    }
}

impl SemFilterParams {
    #[must_use]
    pub fn new(cutoff_hz: f64, resonance: f64, morph: f64) -> Self {
        Self {
            cutoff_hz,
            resonance,
            morph,
            ..Self::default()
        }
    }

    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), SemFilterError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(SemFilterError::InvalidSampleRate);
        }
        let max_cutoff = sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > max_cutoff
        {
            return Err(SemFilterError::InvalidCutoffHz);
        }
        if !self.resonance.is_finite() || !(MIN_RESONANCE..=MAX_RESONANCE).contains(&self.resonance)
        {
            return Err(SemFilterError::InvalidResonance);
        }
        if !self.morph.is_finite() || !(MIN_MORPH..=MAX_MORPH).contains(&self.morph) {
            return Err(SemFilterError::InvalidMorph);
        }
        if !self.drive.is_finite() || !(MIN_DRIVE..=MAX_DRIVE).contains(&self.drive) {
            return Err(SemFilterError::InvalidDrive);
        }
        if !self.mix.is_finite() || !(MIN_MIX..=MAX_MIX).contains(&self.mix) {
            return Err(SemFilterError::InvalidMix);
        }
        if !self.smoothing_ms.is_finite()
            || !(MIN_SMOOTHING_MS..=MAX_SMOOTHING_MS).contains(&self.smoothing_ms)
        {
            return Err(SemFilterError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SemFilterConfig {
    pub sample_rate_hz: f64,
    pub params: SemFilterParams,
    pub oversampling: SemOversampling,
}

impl Default for SemFilterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            params: SemFilterParams::default(),
            oversampling: SemOversampling::X1,
        }
    }
}

impl SemFilterConfig {
    pub fn validate(&self) -> Result<(), SemFilterError> {
        self.params.validate(self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SemFilterFrame {
    pub lp: f64,
    pub bp: f64,
    pub hp: f64,
    pub notch: f64,
    pub morphed: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SemFilterStats {
    pub processed_samples: u64,
    pub peak_output: f64,
    pub peak_internal_state: f64,
    pub self_osc_clamps: u64,
    pub active_cutoff_hz: f64,
    pub active_resonance: f64,
    pub active_morph: f64,
}

#[inline]
pub fn morph_weights(morph: f64) -> (f64, f64) {
    let m = morph.clamp(0.0, 1.0);
    if m <= 0.5 {
        (1.0, m * 2.0)
    } else {
        ((1.0 - m) * 2.0, 1.0)
    }
}

#[inline]
fn resonance_to_damping(resonance: f64) -> f64 {
    let r = resonance.clamp(MIN_RESONANCE, MAX_RESONANCE);
    if r <= 1.0 {
        2.0 - 1.98 * r
    } else {
        let excess = (r - 1.0) / (MAX_RESONANCE - 1.0);
        0.02 - 0.18 * excess
    }
}

#[inline]
fn smoothing_coeff(smoothing_ms: f64, internal_sample_rate_hz: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau_s = smoothing_ms * 0.001;
    let coeff = 1.0 - exp_approx(-1.0 / (tau_s * internal_sample_rate_hz));
    coeff.clamp(1.0e-5, 1.0)
}

#[derive(Debug, Clone, Copy)]
pub struct Sem12dbMorphFilter {
    sample_rate_hz: f64,
    oversampling: SemOversampling,
    internal_sample_rate_hz: f64,
    target_params: SemFilterParams,
    active_cutoff_hz: f64,
    active_resonance: f64,
    active_morph: f64,
    active_drive: f64,
    active_mix: f64,
    smooth_alpha: f64,
    ic1eq: f64,
    ic2eq: f64,
    prev_input: f64,
    g: f64,
    k: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    processed_samples: u64,
    peak_output: f64,
    peak_internal_state: f64,
    self_osc_clamps: u64,
}

impl Sem12dbMorphFilter {
    pub fn new(config: SemFilterConfig) -> Result<Self, SemFilterError> {
        config.validate()?;
        let internal_sample_rate_hz = config.sample_rate_hz * config.oversampling.factor_f64();
        let smooth_alpha = smoothing_coeff(config.params.smoothing_ms, internal_sample_rate_hz);
        let mut filter = Self {
            sample_rate_hz: config.sample_rate_hz,
            oversampling: config.oversampling,
            internal_sample_rate_hz,
            target_params: config.params,
            active_cutoff_hz: config.params.cutoff_hz,
            active_resonance: config.params.resonance,
            active_morph: config.params.morph,
            active_drive: config.params.drive,
            active_mix: config.params.mix,
            smooth_alpha,
            ic1eq: 0.0,
            ic2eq: 0.0,
            prev_input: 0.0,
            g: 0.0,
            k: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            processed_samples: 0,
            peak_output: 0.0,
            peak_internal_state: 0.0,
            self_osc_clamps: 0,
        };
        filter.update_coefficients();
        Ok(filter)
    }

    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
        self.prev_input = 0.0;
        self.processed_samples = 0;
        self.peak_output = 0.0;
        self.peak_internal_state = 0.0;
        self.self_osc_clamps = 0;
    }

    pub fn snap_parameters(&mut self) {
        self.active_cutoff_hz = self.target_params.cutoff_hz;
        self.active_resonance = self.target_params.resonance;
        self.active_morph = self.target_params.morph;
        self.active_drive = self.target_params.drive;
        self.active_mix = self.target_params.mix;
        self.update_coefficients();
    }

    #[must_use]
    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    #[must_use]
    pub fn oversampling(&self) -> SemOversampling {
        self.oversampling
    }

    #[must_use]
    pub fn params(&self) -> SemFilterParams {
        self.target_params
    }

    pub fn set_params(&mut self, params: SemFilterParams) -> Result<(), SemFilterError> {
        params.validate(self.sample_rate_hz)?;
        self.target_params = params;
        self.smooth_alpha = smoothing_coeff(params.smoothing_ms, self.internal_sample_rate_hz);
        if params.smoothing_ms <= 0.0 {
            self.snap_parameters();
        }
        Ok(())
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), SemFilterError> {
        let mut next = self.target_params;
        next.cutoff_hz = cutoff_hz;
        self.set_params(next)
    }

    pub fn set_resonance(&mut self, resonance: f64) -> Result<(), SemFilterError> {
        let mut next = self.target_params;
        next.resonance = resonance;
        self.set_params(next)
    }

    pub fn set_morph(&mut self, morph: f64) -> Result<(), SemFilterError> {
        let mut next = self.target_params;
        next.morph = morph;
        self.set_params(next)
    }

    pub fn set_drive(&mut self, drive: f64) -> Result<(), SemFilterError> {
        let mut next = self.target_params;
        next.drive = drive;
        self.set_params(next)
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), SemFilterError> {
        let mut next = self.target_params;
        next.mix = mix;
        self.set_params(next)
    }

    pub fn set_mode(&mut self, mode: SemFilterMode) {
        self.target_params.mode = mode;
    }

    #[must_use]
    pub fn stats(&self) -> SemFilterStats {
        SemFilterStats {
            processed_samples: self.processed_samples,
            peak_output: self.peak_output,
            peak_internal_state: self.peak_internal_state,
            self_osc_clamps: self.self_osc_clamps,
            active_cutoff_hz: self.active_cutoff_hz,
            active_resonance: self.active_resonance,
            active_morph: self.active_morph,
        }
    }

    fn update_coefficients(&mut self) {
        let max_cutoff = self.internal_sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO;
        let fc = self.active_cutoff_hz.clamp(MIN_CUTOFF_HZ, max_cutoff);
        let g = tan_half_nyquist(PI * fc / self.internal_sample_rate_hz);
        let k = resonance_to_damping(self.active_resonance);
        let denom = 1.0 + g * (g + k);
        let safe_denom = if abs_f64(denom) < 1.0e-6 {
            if denom < 0.0 { -1.0e-6 } else { 1.0e-6 }
        } else {
            denom
        };
        self.g = g;
        self.k = k;
        self.a1 = 1.0 / safe_denom;
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    #[inline]
    fn step_smoother(&mut self) {
        let a = self.smooth_alpha;
        if a >= 1.0 {
            self.active_cutoff_hz = self.target_params.cutoff_hz;
            self.active_resonance = self.target_params.resonance;
            self.active_morph = self.target_params.morph;
            self.active_drive = self.target_params.drive;
            self.active_mix = self.target_params.mix;
            self.update_coefficients();
            return;
        }
        let cutoff_diff = abs_f64(self.target_params.cutoff_hz - self.active_cutoff_hz);
        let res_diff = abs_f64(self.target_params.resonance - self.active_resonance);
        let morph_diff = abs_f64(self.target_params.morph - self.active_morph);
        let drive_diff = abs_f64(self.target_params.drive - self.active_drive);
        let mix_diff = abs_f64(self.target_params.mix - self.active_mix);

        if cutoff_diff > 1.0e-4 || res_diff > 1.0e-6 {
            self.active_cutoff_hz += (self.target_params.cutoff_hz - self.active_cutoff_hz) * a;
            self.active_resonance += (self.target_params.resonance - self.active_resonance) * a;
            self.update_coefficients();
        } else {
            self.active_cutoff_hz = self.target_params.cutoff_hz;
            self.active_resonance = self.target_params.resonance;
        }
        if morph_diff > 1.0e-6 {
            self.active_morph += (self.target_params.morph - self.active_morph) * a;
        } else {
            self.active_morph = self.target_params.morph;
        }
        if drive_diff > 1.0e-6 {
            self.active_drive += (self.target_params.drive - self.active_drive) * a;
        } else {
            self.active_drive = self.target_params.drive;
        }
        if mix_diff > 1.0e-6 {
            self.active_mix += (self.target_params.mix - self.active_mix) * a;
        } else {
            self.active_mix = self.target_params.mix;
        }
    }

    #[inline]
    fn tick_core(&mut self, sample: f64) -> SemFilterFrame {
        self.step_smoother();

        let driven = sample * self.active_drive;
        let input_sat = if abs_f64(self.active_drive - 1.0) > 1.0e-6 {
            soft_clip_tanh(driven) / soft_clip_tanh(self.active_drive).max(0.1)
        } else {
            driven
        };

        let self_osc_active = self.active_resonance >= SELF_OSC_THRESHOLD;
        let ic1_fb = if self_osc_active {
            let limited = soft_clip_tanh(self.ic1eq * 0.65) / 0.65;
            if abs_f64(self.ic1eq) > 1.25 {
                self.self_osc_clamps += 1;
            }
            limited
        } else {
            self.ic1eq
        };

        let v3 = input_sat - self.ic2eq;
        let v1 = self.a1 * ic1_fb + self.a2 * v3;
        let v2 = self.ic2eq + self.a2 * ic1_fb + self.a3 * v3;

        let mut next_ic1 = 2.0 * v1 - self.ic1eq;
        let mut next_ic2 = 2.0 * v2 - self.ic2eq;

        if self_osc_active || abs_f64(next_ic1) > MAX_STATE_MAGNITUDE {
            let clamped = soft_clip_tanh(next_ic1 * 0.5) * 2.0;
            if abs_f64(next_ic1) > MAX_STATE_MAGNITUDE {
                self.self_osc_clamps += 1;
            }
            next_ic1 = clamped;
        }
        if self_osc_active || abs_f64(next_ic2) > MAX_STATE_MAGNITUDE {
            let clamped = soft_clip_tanh(next_ic2 * 0.5) * 2.0;
            if abs_f64(next_ic2) > MAX_STATE_MAGNITUDE {
                self.self_osc_clamps += 1;
            }
            next_ic2 = clamped;
        }

        self.ic1eq = flush_denormal(next_ic1);
        self.ic2eq = flush_denormal(next_ic2);

        let state_mag = abs_f64(self.ic1eq).max(abs_f64(self.ic2eq));
        if state_mag > self.peak_internal_state {
            self.peak_internal_state = state_mag;
        }

        let lp = v2;
        let bp = v1;
        let hp = input_sat - self.k * v1 - v2;
        let notch = lp + hp;

        let wet = match self.target_params.mode {
            SemFilterMode::MorphLpNotchHp => {
                let (w_lp, w_hp) = morph_weights(self.active_morph);
                w_lp * lp + w_hp * hp
            }
            SemFilterMode::LowPass => lp,
            SemFilterMode::Notch => notch,
            SemFilterMode::HighPass => hp,
            SemFilterMode::BandPass => bp,
        };

        let out = if self_osc_active {
            soft_clip_tanh(wet * 0.85) / 0.85
        } else {
            wet
        };
        let mixed = sample * (1.0 - self.active_mix) + out * self.active_mix;

        SemFilterFrame {
            lp,
            bp,
            hp,
            notch,
            morphed: mixed,
        }
    }

    pub fn process_frame(&mut self, input: f64) -> Result<SemFilterFrame, SemFilterError> {
        if !input.is_finite() {
            return Err(SemFilterError::NonFiniteInput);
        }
        let factor = self.oversampling.factor();
        let inv_factor = 1.0 / self.oversampling.factor_f64();
        let mut last = SemFilterFrame::default();
        let mut acc_lp = 0.0;
        let mut acc_bp = 0.0;
        let mut acc_hp = 0.0;
        let mut acc_notch = 0.0;
        let mut acc_morphed = 0.0;

        let mut step = 1_usize;
        while step <= factor {
            let t = (step as f64) * inv_factor;
            let interp = self.prev_input + (input - self.prev_input) * t;
            let frame = self.tick_core(interp);
            acc_lp += frame.lp;
            acc_bp += frame.bp;
            acc_hp += frame.hp;
            acc_notch += frame.notch;
            acc_morphed += frame.morphed;
            last = frame;
            step += 1;
        }
        self.prev_input = input;

        let out_frame = if factor == 1 {
            last
        } else {
            SemFilterFrame {
                lp: acc_lp * inv_factor,
                bp: acc_bp * inv_factor,
                hp: acc_hp * inv_factor,
                notch: acc_notch * inv_factor,
                morphed: acc_morphed * inv_factor,
            }
        };

        self.processed_samples = self.processed_samples.saturating_add(1);
        let mag = abs_f64(out_frame.morphed);
        if mag > self.peak_output {
            self.peak_output = mag;
        }
        Ok(out_frame)
    }

    pub fn process_sample(&mut self, input: f64) -> Result<f64, SemFilterError> {
        Ok(self.process_frame(input)?.morphed)
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), SemFilterError> {
        if input.len() != output.len() {
            return Err(SemFilterError::BufferLengthMismatch);
        }
        let mut idx = 0_usize;
        while idx < input.len() {
            output[idx] = self.process_sample(input[idx])?;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) -> Result<(), SemFilterError> {
        let mut idx = 0_usize;
        while idx < buffer.len() {
            buffer[idx] = self.process_sample(buffer[idx])?;
            idx += 1;
        }
        Ok(())
    }

    pub fn magnitude_response_db(&self, freq_hz: f64) -> Result<f64, SemFilterError> {
        let nyquist = self.sample_rate_hz * 0.5;
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= nyquist {
            return Err(SemFilterError::InvalidFrequencyProbe);
        }
        let fc = self.target_params.cutoff_hz.clamp(
            MIN_CUTOFF_HZ,
            self.sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO,
        );
        let ratio = freq_hz / fc;
        let r2 = ratio * ratio;
        let k = resonance_to_damping(self.target_params.resonance).max(0.02);
        let den_re = 1.0 - r2;
        let den_im = k * ratio;
        let den_mag = sqrt_newton(den_re * den_re + den_im * den_im).max(1.0e-9);

        let num_mag = match self.target_params.mode {
            SemFilterMode::MorphLpNotchHp => {
                let (w_lp, w_hp) = morph_weights(self.target_params.morph);
                abs_f64(w_lp - w_hp * r2)
            }
            SemFilterMode::LowPass => 1.0,
            SemFilterMode::Notch => abs_f64(1.0 - r2),
            SemFilterMode::HighPass => r2,
            SemFilterMode::BandPass => ratio,
        };
        let mag = (num_mag / den_mag).max(1.0e-6);
        Ok(20.0 * log10_approx(mag))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Sem12dbMorphFilterStereo {
    left: Sem12dbMorphFilter,
    right: Sem12dbMorphFilter,
    base_cutoff_hz: f64,
    spread_hz: f64,
}

impl Sem12dbMorphFilterStereo {
    pub fn new(config: SemFilterConfig, spread_hz: f64) -> Result<Self, SemFilterError> {
        if !spread_hz.is_finite() {
            return Err(SemFilterError::InvalidCutoffHz);
        }
        let mut left_cfg = config;
        let mut right_cfg = config;
        let max_cutoff = config.sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO;
        left_cfg.params.cutoff_hz =
            (config.params.cutoff_hz - spread_hz * 0.5).clamp(MIN_CUTOFF_HZ, max_cutoff);
        right_cfg.params.cutoff_hz =
            (config.params.cutoff_hz + spread_hz * 0.5).clamp(MIN_CUTOFF_HZ, max_cutoff);
        Ok(Self {
            left: Sem12dbMorphFilter::new(left_cfg)?,
            right: Sem12dbMorphFilter::new(right_cfg)?,
            base_cutoff_hz: config.params.cutoff_hz,
            spread_hz,
        })
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn set_params(&mut self, params: SemFilterParams) -> Result<(), SemFilterError> {
        params.validate(self.left.sample_rate_hz())?;
        self.base_cutoff_hz = params.cutoff_hz;
        let max_cutoff = self.left.sample_rate_hz() * MAX_CUTOFF_NYQUIST_RATIO;
        let mut lp = params;
        let mut rp = params;
        lp.cutoff_hz = (params.cutoff_hz - self.spread_hz * 0.5).clamp(MIN_CUTOFF_HZ, max_cutoff);
        rp.cutoff_hz = (params.cutoff_hz + self.spread_hz * 0.5).clamp(MIN_CUTOFF_HZ, max_cutoff);
        self.left.set_params(lp)?;
        self.right.set_params(rp)?;
        Ok(())
    }

    pub fn set_spread_hz(&mut self, spread_hz: f64) -> Result<(), SemFilterError> {
        if !spread_hz.is_finite() {
            return Err(SemFilterError::InvalidCutoffHz);
        }
        self.spread_hz = spread_hz;
        let mut p = self.left.params();
        p.cutoff_hz = self.base_cutoff_hz;
        self.set_params(p)
    }

    pub fn process_sample(&mut self, left: f64, right: f64) -> Result<(f64, f64), SemFilterError> {
        Ok((
            self.left.process_sample(left)?,
            self.right.process_sample(right)?,
        ))
    }

    pub fn process_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), SemFilterError> {
        self.left.process_block(in_l, out_l)?;
        self.right.process_block(in_r, out_r)?;
        Ok(())
    }

    #[must_use]
    pub fn left_stats(&self) -> SemFilterStats {
        self.left.stats()
    }

    #[must_use]
    pub fn right_stats(&self) -> SemFilterStats {
        self.right.stats()
    }
}

#[cfg(test)]
mod tests;
