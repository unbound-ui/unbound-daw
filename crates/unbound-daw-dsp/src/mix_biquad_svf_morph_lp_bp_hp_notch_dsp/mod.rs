#![cfg_attr(not(test), no_std)]

use core::f64::consts::PI;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 5.0;
const MAX_NYQUIST_RATIO: f64 = 0.485;
const MIN_Q: f64 = 0.05;
const MAX_Q: f64 = 100.0;
const MIN_CLAMP_CEILING: f64 = 0.25;
const MAX_CLAMP_CEILING: f64 = 16.0;
const MIN_DRIVE: f64 = 0.05;
const MAX_DRIVE: f64 = 16.0;
const MAX_SMOOTH_MS: f64 = 500.0;
const DENORMAL_GUARD: f64 = 1.0e-24;
const ONE_THIRD: f64 = 1.0 / 3.0;
const TWO_THIRDS: f64 = 2.0 / 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvfMorphError {
    InvalidSampleRate,
    InvalidCutoff,
    InvalidQ,
    InvalidMorph,
    InvalidClampCeiling,
    InvalidDrive,
    InvalidDryWet,
    InvalidSmoothMs,
    BufferLengthMismatch,
}

impl SvfMorphError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是有限数值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCutoff => "截止频率必须是有限数值且位于 5 Hz 至奈奎斯特安全上限之间",
            Self::InvalidQ => "品质因数 Q 必须是有限数值且位于 0.05 至 100.0 之间",
            Self::InvalidMorph => "变形参数 morph 必须是有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidClampCeiling => "自激钳位上限必须是有限数值且位于 0.25 至 16.0 之间",
            Self::InvalidDrive => "输入驱动增益必须是有限数值且位于 0.05 至 16.0 之间",
            Self::InvalidDryWet => "干湿比 dry_wet 必须是有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidSmoothMs => "参数平滑时间必须是有限数值且位于 0.0 至 500.0 毫秒之间",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvfResponseMode {
    LowPass,
    BandPass,
    HighPass,
    Notch,
    Morph,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvfMorphConfig {
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
    pub q: f64,
    pub morph: f64,
    pub mode: SvfResponseMode,
    pub bp_normalized: bool,
    pub self_osc_clamp: bool,
    pub clamp_ceiling: f64,
    pub drive: f64,
    pub dry_wet: f64,
    pub smooth_ms: f64,
}

impl Default for SvfMorphConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            cutoff_hz: 1_000.0,
            q: 0.707_106_781_186_547_6,
            morph: 0.0,
            mode: SvfResponseMode::Morph,
            bp_normalized: true,
            self_osc_clamp: true,
            clamp_ceiling: 2.0,
            drive: 1.0,
            dry_wet: 1.0,
            smooth_ms: 8.0,
        }
    }
}

impl SvfMorphConfig {
    pub fn validate(&self) -> Result<(), SvfMorphError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SvfMorphError::InvalidSampleRate);
        }
        let max_cutoff = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > max_cutoff
        {
            return Err(SvfMorphError::InvalidCutoff);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(SvfMorphError::InvalidQ);
        }
        if !self.morph.is_finite() || self.morph < 0.0 || self.morph > 1.0 {
            return Err(SvfMorphError::InvalidMorph);
        }
        if !self.clamp_ceiling.is_finite()
            || self.clamp_ceiling < MIN_CLAMP_CEILING
            || self.clamp_ceiling > MAX_CLAMP_CEILING
        {
            return Err(SvfMorphError::InvalidClampCeiling);
        }
        if !self.drive.is_finite() || self.drive < MIN_DRIVE || self.drive > MAX_DRIVE {
            return Err(SvfMorphError::InvalidDrive);
        }
        if !self.dry_wet.is_finite() || self.dry_wet < 0.0 || self.dry_wet > 1.0 {
            return Err(SvfMorphError::InvalidDryWet);
        }
        if !self.smooth_ms.is_finite() || self.smooth_ms < 0.0 || self.smooth_ms > MAX_SMOOTH_MS {
            return Err(SvfMorphError::InvalidSmoothMs);
        }
        Ok(())
    }

    pub fn effective_morph(&self) -> f64 {
        match self.mode {
            SvfResponseMode::LowPass => 0.0,
            SvfResponseMode::BandPass => ONE_THIRD,
            SvfResponseMode::HighPass => TWO_THIRDS,
            SvfResponseMode::Notch => 1.0,
            SvfResponseMode::Morph => self.morph.clamp(0.0, 1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvfCoeffs {
    pub g: f64,
    pub k: f64,
    pub a1: f64,
    pub a2: f64,
    pub a3: f64,
    pub w_lp: f64,
    pub w_bp: f64,
    pub w_hp: f64,
    pub w_notch: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvfChannelOutputs {
    pub lp: f64,
    pub bp: f64,
    pub hp: f64,
    pub notch: f64,
    pub morphed: f64,
    pub clamped: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvfMorphFrameMetrics {
    pub peak_output: f64,
    pub peak_state: f64,
    pub clamp_events: u64,
    pub sanitized_events: u64,
}

impl Default for SvfMorphFrameMetrics {
    fn default() -> Self {
        Self {
            peak_output: 0.0,
            peak_state: 0.0,
            clamp_events: 0,
            sanitized_events: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvfMorphCore {
    config: SvfMorphConfig,
    cur_cutoff_hz: f64,
    cur_q: f64,
    cur_morph: f64,
    cur_drive: f64,
    cur_dry_wet: f64,
    smooth_coeff: f64,
    coeffs: SvfCoeffs,
    ic1eq: f64,
    ic2eq: f64,
    last_clamped: bool,
    metrics: SvfMorphFrameMetrics,
}

impl SvfMorphCore {
    pub fn new(config: SvfMorphConfig) -> Result<Self, SvfMorphError> {
        config.validate()?;
        let eff_morph = config.effective_morph();
        let coeffs = compute_coeffs(config.sample_rate_hz, config.cutoff_hz, config.q, eff_morph);
        let smooth_coeff = compute_smooth_coeff(config.sample_rate_hz, config.smooth_ms);
        Ok(Self {
            config,
            cur_cutoff_hz: config.cutoff_hz,
            cur_q: config.q,
            cur_morph: eff_morph,
            cur_drive: config.drive,
            cur_dry_wet: config.dry_wet,
            smooth_coeff,
            coeffs,
            ic1eq: 0.0,
            ic2eq: 0.0,
            last_clamped: false,
            metrics: SvfMorphFrameMetrics::default(),
        })
    }

    pub fn config(&self) -> SvfMorphConfig {
        self.config
    }

    pub fn coeffs(&self) -> SvfCoeffs {
        self.coeffs
    }

    pub fn state(&self) -> (f64, f64) {
        (self.ic1eq, self.ic2eq)
    }

    pub fn is_clamping(&self) -> bool {
        self.last_clamped
    }

    pub fn metrics(&self) -> SvfMorphFrameMetrics {
        self.metrics
    }

    pub fn reset_metrics(&mut self) {
        self.metrics = SvfMorphFrameMetrics::default();
    }

    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
        self.last_clamped = false;
        let eff_morph = self.config.effective_morph();
        self.cur_cutoff_hz = self.config.cutoff_hz;
        self.cur_q = self.config.q;
        self.cur_morph = eff_morph;
        self.cur_drive = self.config.drive;
        self.cur_dry_wet = self.config.dry_wet;
        self.coeffs = compute_coeffs(
            self.config.sample_rate_hz,
            self.cur_cutoff_hz,
            self.cur_q,
            self.cur_morph,
        );
        self.metrics = SvfMorphFrameMetrics::default();
    }

    pub fn set_config(&mut self, config: SvfMorphConfig) -> Result<(), SvfMorphError> {
        config.validate()?;
        self.config = config;
        self.smooth_coeff = compute_smooth_coeff(config.sample_rate_hz, config.smooth_ms);
        if self.smooth_coeff <= 0.0 {
            self.cur_cutoff_hz = config.cutoff_hz;
            self.cur_q = config.q;
            self.cur_morph = config.effective_morph();
            self.cur_drive = config.drive;
            self.cur_dry_wet = config.dry_wet;
            self.coeffs = compute_coeffs(
                config.sample_rate_hz,
                self.cur_cutoff_hz,
                self.cur_q,
                self.cur_morph,
            );
        }
        Ok(())
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), SvfMorphError> {
        let mut next = self.config;
        next.cutoff_hz = cutoff_hz;
        self.set_config(next)
    }

    pub fn set_q(&mut self, q: f64) -> Result<(), SvfMorphError> {
        let mut next = self.config;
        next.q = q;
        self.set_config(next)
    }

    pub fn set_morph(&mut self, morph: f64) -> Result<(), SvfMorphError> {
        let mut next = self.config;
        next.morph = morph;
        next.mode = SvfResponseMode::Morph;
        self.set_config(next)
    }

    pub fn set_mode(&mut self, mode: SvfResponseMode) -> Result<(), SvfMorphError> {
        let mut next = self.config;
        next.mode = mode;
        self.set_config(next)
    }

    pub fn prime_impulse(&mut self, amplitude: f64) {
        if amplitude.is_finite() {
            let ceiling = self.config.clamp_ceiling;
            let (s1, _) = apply_clamp(amplitude, ceiling, self.config.self_osc_clamp);
            self.ic1eq = s1;
            self.ic2eq = 0.0;
        }
    }

    fn advance_smoothing(&mut self) {
        let target_morph = self.config.effective_morph();
        let c = self.smooth_coeff;
        if c <= 0.0 {
            return;
        }
        let inv = 1.0 - c;
        let next_cutoff = inv * self.config.cutoff_hz + c * self.cur_cutoff_hz;
        let next_q = inv * self.config.q + c * self.cur_q;
        let next_morph = inv * target_morph + c * self.cur_morph;
        let next_drive = inv * self.config.drive + c * self.cur_drive;
        let next_dry_wet = inv * self.config.dry_wet + c * self.cur_dry_wet;

        let changed = (next_cutoff - self.cur_cutoff_hz).abs() > 1.0e-9
            || (next_q - self.cur_q).abs() > 1.0e-9
            || (next_morph - self.cur_morph).abs() > 1.0e-9;

        self.cur_cutoff_hz = next_cutoff;
        self.cur_q = next_q;
        self.cur_morph = next_morph;
        self.cur_drive = next_drive;
        self.cur_dry_wet = next_dry_wet;

        if changed {
            self.coeffs = compute_coeffs(
                self.config.sample_rate_hz,
                self.cur_cutoff_hz,
                self.cur_q,
                self.cur_morph,
            );
        }
    }

    pub fn process_sample_all(&mut self, input: f64) -> SvfChannelOutputs {
        self.advance_smoothing();
        let dry = if input.is_finite() {
            input
        } else {
            self.metrics.sanitized_events = self.metrics.sanitized_events.saturating_add(1);
            0.0
        };

        let driven = if (self.cur_drive - 1.0).abs() > 1.0e-12 {
            let scaled = dry * self.cur_drive;
            if self.config.self_osc_clamp {
                self.config.clamp_ceiling * soft_clip_c1(scaled / self.config.clamp_ceiling)
            } else {
                scaled
            }
        } else {
            dry
        };

        let c = self.coeffs;
        let v3 = driven - self.ic2eq;
        let raw_v1 = c.a1 * self.ic1eq + c.a2 * v3;
        let raw_v2 = self.ic2eq + c.a2 * self.ic1eq + c.a3 * v3;

        let (v1, clamped_v1) = apply_clamp(
            raw_v1,
            self.config.clamp_ceiling,
            self.config.self_osc_clamp,
        );
        let (v2, clamped_v2) = apply_clamp(
            raw_v2,
            self.config.clamp_ceiling,
            self.config.self_osc_clamp,
        );

        let next_ic1 = flush_denormal(2.0 * v1 - self.ic1eq);
        let next_ic2 = flush_denormal(2.0 * v2 - self.ic2eq);

        let (safe_ic1, clamped_s1) = apply_clamp(
            next_ic1,
            self.config.clamp_ceiling * 2.0,
            self.config.self_osc_clamp,
        );
        let (safe_ic2, clamped_s2) = apply_clamp(
            next_ic2,
            self.config.clamp_ceiling * 2.0,
            self.config.self_osc_clamp,
        );

        self.ic1eq = if safe_ic1.is_finite() { safe_ic1 } else { 0.0 };
        self.ic2eq = if safe_ic2.is_finite() { safe_ic2 } else { 0.0 };

        let clamped = clamped_v1 || clamped_v2 || clamped_s1 || clamped_s2;
        self.last_clamped = clamped;
        if clamped {
            self.metrics.clamp_events = self.metrics.clamp_events.saturating_add(1);
        }

        let lp = v2;
        let bp = if self.config.bp_normalized {
            c.k * v1
        } else {
            v1
        };
        let hp = driven - c.k * v1 - v2;
        let notch = lp + hp;

        let wet = c.w_lp * lp + c.w_bp * bp + c.w_hp * hp + c.w_notch * notch;
        let mixed = dry * (1.0 - self.cur_dry_wet) + wet * self.cur_dry_wet;
        let morphed = if mixed.is_finite() {
            mixed
        } else {
            self.metrics.sanitized_events = self.metrics.sanitized_events.saturating_add(1);
            0.0
        };

        let abs_out = morphed.abs();
        if abs_out > self.metrics.peak_output {
            self.metrics.peak_output = abs_out;
        }
        let abs_state = self.ic1eq.abs().max(self.ic2eq.abs());
        if abs_state > self.metrics.peak_state {
            self.metrics.peak_state = abs_state;
        }

        SvfChannelOutputs {
            lp,
            bp,
            hp,
            notch,
            morphed,
            clamped,
        }
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        self.process_sample_all(input).morphed
    }

    pub fn process_block(&mut self, samples: &mut [f64]) {
        for s in samples.iter_mut() {
            *s = self.process_sample(*s);
        }
    }

    pub fn process_block_f32(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            *s = self.process_sample(*s as f64) as f32;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvfMorphStereo {
    left: SvfMorphCore,
    right: SvfMorphCore,
}

impl SvfMorphStereo {
    pub fn new(config: SvfMorphConfig) -> Result<Self, SvfMorphError> {
        let left = SvfMorphCore::new(config)?;
        let right = SvfMorphCore::new(config)?;
        Ok(Self { left, right })
    }

    pub fn set_config(&mut self, config: SvfMorphConfig) -> Result<(), SvfMorphError> {
        config.validate()?;
        self.left.set_config(config)?;
        self.right.set_config(config)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(&mut self, l: f64, r: f64) -> (f64, f64) {
        (self.left.process_sample(l), self.right.process_sample(r))
    }

    pub fn process_buffers(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), SvfMorphError> {
        if left.len() != right.len() {
            return Err(SvfMorphError::BufferLengthMismatch);
        }
        for i in 0..left.len() {
            left[i] = self.left.process_sample(left[i]);
            right[i] = self.right.process_sample(right[i]);
        }
        Ok(())
    }

    pub fn metrics(&self) -> (SvfMorphFrameMetrics, SvfMorphFrameMetrics) {
        (self.left.metrics(), self.right.metrics())
    }

    pub fn left(&self) -> &SvfMorphCore {
        &self.left
    }

    pub fn right(&self) -> &SvfMorphCore {
        &self.right
    }
}

pub fn compute_morph_weights(morph: f64) -> (f64, f64, f64, f64) {
    let m = morph.clamp(0.0, 1.0);
    if m <= ONE_THIRD {
        let t = (m / ONE_THIRD).clamp(0.0, 1.0);
        (1.0 - t, t, 0.0, 0.0)
    } else if m <= TWO_THIRDS {
        let t = ((m - ONE_THIRD) / ONE_THIRD).clamp(0.0, 1.0);
        (0.0, 1.0 - t, t, 0.0)
    } else {
        let t = ((m - TWO_THIRDS) / ONE_THIRD).clamp(0.0, 1.0);
        (0.0, 0.0, 1.0 - t, t)
    }
}

pub fn compute_coeffs(sample_rate_hz: f64, cutoff_hz: f64, q: f64, morph: f64) -> SvfCoeffs {
    let clamped_sr = sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let max_fc = clamped_sr * MAX_NYQUIST_RATIO;
    let fc = cutoff_hz.clamp(MIN_CUTOFF_HZ, max_fc);
    let safe_q = q.clamp(MIN_Q, MAX_Q);
    let g = tan_approx(PI * fc / clamped_sr);
    let k = 1.0 / safe_q;
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    let a3 = g * a2;
    let (w_lp, w_bp, w_hp, w_notch) = compute_morph_weights(morph);
    SvfCoeffs {
        g,
        k,
        a1,
        a2,
        a3,
        w_lp,
        w_bp,
        w_hp,
        w_notch,
    }
}

fn compute_smooth_coeff(sample_rate_hz: f64, smooth_ms: f64) -> f64 {
    if smooth_ms <= 0.0 {
        return 0.0;
    }
    let tau = smooth_ms * 0.001 * sample_rate_hz;
    if tau <= 1.0e-6 {
        return 0.0;
    }
    exp_neg_approx(1.0 / tau)
}

fn flush_denormal(x: f64) -> f64 {
    if x.abs() < DENORMAL_GUARD { 0.0 } else { x }
}

fn apply_clamp(value: f64, ceiling: f64, enabled: bool) -> (f64, bool) {
    if !enabled {
        return (value, false);
    }
    let abs_v = value.abs();
    if abs_v <= ceiling * 0.85 {
        return (value, false);
    }
    let normalized = value / ceiling;
    let saturated = ceiling * soft_clip_c1(normalized);
    (saturated, true)
}

fn soft_clip_c1(x: f64) -> f64 {
    if x >= 3.0 {
        1.0
    } else if x <= -3.0 {
        -1.0
    } else {
        let x2 = x * x;
        x * (27.0 + x2) / (27.0 + 9.0 * x2)
    }
}

fn tan_pade_small(u: f64) -> f64 {
    let u2 = u * u;
    u * (15.0 - u2) / (15.0 - 6.0 * u2)
}

fn tan_approx(x: f64) -> f64 {
    let clamped = x.clamp(1.0e-6, PI * MAX_NYQUIST_RATIO);
    let u = clamped * 0.125;
    let t1 = tan_pade_small(u);
    let t2 = (2.0 * t1) / (1.0 - t1 * t1);
    let t3 = (2.0 * t2) / (1.0 - t2 * t2);
    (2.0 * t3) / (1.0 - t3 * t3)
}

fn exp_neg_approx(x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x >= 20.0 {
        return 0.0;
    }
    let t = x * 0.125;
    let t2 = t * t;
    let num = 1.0 - 0.5 * t + t2 * (1.0 / 12.0);
    let den = 1.0 + 0.5 * t + t2 * (1.0 / 12.0);
    let r = num / den;
    let r2 = r * r;
    let r4 = r2 * r2;
    (r4 * r4).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests;
