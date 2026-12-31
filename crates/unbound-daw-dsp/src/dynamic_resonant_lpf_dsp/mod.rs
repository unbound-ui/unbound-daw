#[cfg(test)]
mod tests;

use core::fmt;

const DENORMAL_FLOOR: f64 = 1e-24;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 20.0;
const MAX_CUTOFF_LIMIT_HZ: f64 = 20_000.0;
const NYQUIST_GUARD_RATIO: f64 = 0.45;
const MAX_RESONANCE: f64 = 0.98;
const MIN_SENSITIVITY: f64 = 0.1;
const MAX_SENSITIVITY: f64 = 20.0;
const MIN_ATTACK_MS: f64 = 0.1;
const MAX_ATTACK_MS: f64 = 500.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 2_000.0;
const MAX_DRIVE: f64 = 4.0;
const MIN_OUTPUT_GAIN_DB: f64 = -24.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;

const PI: f64 = core::f64::consts::PI;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4: f64 = core::f64::consts::FRAC_PI_4;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const SQRT_2: f64 = core::f64::consts::SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicResonantLpfError {
    InvalidSampleRate,
    InvalidCutoffRange,
    InvalidResonance,
    InvalidSensitivity,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidDrive,
    InvalidDryWetMix,
    InvalidOutputGainDb,
    InvalidBufferShape,
}

impl DynamicResonantLpfError {
    #[must_use]
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCutoffRange => {
                "截止频率范围非法，需满足 20 Hz <= 最低 <= 最高 <= 奈奎斯特安全上限"
            }
            Self::InvalidResonance => "谐振系数必须为有限值且位于 0.0 至 0.98 之间",
            Self::InvalidSensitivity => "包络灵敏度必须为有限值且位于 0.1 至 20.0 之间",
            Self::InvalidAttackMs => "起音时间必须为有限值且位于 0.1 ms 至 500.0 ms 之间",
            Self::InvalidReleaseMs => "释放时间必须为有限值且位于 1.0 ms 至 2000.0 ms 之间",
            Self::InvalidDrive => "饱和驱动量必须为有限值且位于 0.0 至 4.0 之间",
            Self::InvalidDryWetMix => "干湿比必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputGainDb => "输出增益必须为有限值且位于 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidBufferShape => "音频缓冲通道长度不匹配或交错声道长度不是偶数",
        }
    }
}

impl fmt::Display for DynamicResonantLpfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicResonantLpfConfig {
    pub sample_rate_hz: f64,
    pub min_cutoff_hz: f64,
    pub max_cutoff_hz: f64,
    pub resonance: f64,
    pub sensitivity: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub drive: f64,
    pub dry_wet_mix: f64,
    pub output_gain_db: f64,
    pub direction: SweepDirection,
    pub detector_mode: DetectorMode,
    pub stereo_link: bool,
    pub bypassed: bool,
}

impl DynamicResonantLpfConfig {
    pub fn classic_autowah(sample_rate_hz: f64) -> Result<Self, DynamicResonantLpfError> {
        let max_safe = max_cutoff_for_sample_rate(sample_rate_hz);
        let config = Self {
            sample_rate_hz,
            min_cutoff_hz: 180.0,
            max_cutoff_hz: min_f64(3_200.0, max_safe),
            resonance: 0.65,
            sensitivity: 2.5,
            attack_ms: 4.0,
            release_ms: 90.0,
            drive: 0.35,
            dry_wet_mix: 1.0,
            output_gain_db: 0.0,
            direction: SweepDirection::Up,
            detector_mode: DetectorMode::Peak,
            stereo_link: true,
            bypassed: false,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), DynamicResonantLpfError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DynamicResonantLpfError::InvalidSampleRate);
        }
        let max_safe = max_cutoff_for_sample_rate(self.sample_rate_hz);
        if !self.min_cutoff_hz.is_finite()
            || !self.max_cutoff_hz.is_finite()
            || self.min_cutoff_hz < MIN_CUTOFF_HZ
            || self.max_cutoff_hz < self.min_cutoff_hz
            || self.max_cutoff_hz > max_safe
        {
            return Err(DynamicResonantLpfError::InvalidCutoffRange);
        }
        if !self.resonance.is_finite() || self.resonance < 0.0 || self.resonance > MAX_RESONANCE {
            return Err(DynamicResonantLpfError::InvalidResonance);
        }
        if !self.sensitivity.is_finite()
            || self.sensitivity < MIN_SENSITIVITY
            || self.sensitivity > MAX_SENSITIVITY
        {
            return Err(DynamicResonantLpfError::InvalidSensitivity);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(DynamicResonantLpfError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(DynamicResonantLpfError::InvalidReleaseMs);
        }
        if !self.drive.is_finite() || self.drive < 0.0 || self.drive > MAX_DRIVE {
            return Err(DynamicResonantLpfError::InvalidDrive);
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(DynamicResonantLpfError::InvalidDryWetMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(DynamicResonantLpfError::InvalidOutputGainDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicResonantLpfTelemetry {
    pub envelope_level: f32,
    pub cutoff_left_hz: f32,
    pub cutoff_right_hz: f32,
    pub peak_input: f32,
    pub peak_output: f32,
    pub saturated_samples: u64,
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeState {
    level: f64,
    rms_sq: f64,
}

impl EnvelopeState {
    fn cleared() -> Self {
        Self {
            level: 0.0,
            rms_sq: 0.0,
        }
    }

    fn reset(&mut self) {
        self.level = 0.0;
        self.rms_sq = 0.0;
    }

    fn tick(
        &mut self,
        sample: f64,
        mode: DetectorMode,
        sensitivity: f64,
        attack_coeff: f64,
        release_coeff: f64,
    ) -> f64 {
        let abs_x = sample.abs();
        let target = match mode {
            DetectorMode::Peak => abs_x * sensitivity,
            DetectorMode::Rms => {
                let sq = abs_x * abs_x;
                let coeff = if sq > self.rms_sq {
                    attack_coeff
                } else {
                    release_coeff
                };
                self.rms_sq = flush_denormal(coeff * self.rms_sq + (1.0 - coeff) * sq);
                sqrt_f64(self.rms_sq) * sensitivity
            }
        };
        let coeff = if target > self.level {
            attack_coeff
        } else {
            release_coeff
        };
        self.level = flush_denormal(coeff * self.level + (1.0 - coeff) * target);
        clamp_f64(self.level, 0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy)]
struct SvfChannelState {
    ic1eq: f64,
    ic2eq: f64,
}

impl SvfChannelState {
    fn cleared() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    fn tick_lowpass(&mut self, input: f64, g: f64, damping_k: f64) -> f64 {
        let a1 = 1.0 / (1.0 + g * (g + damping_k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = input - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        let next_ic1 = 2.0 * v1 - self.ic1eq;
        let next_ic2 = 2.0 * v2 - self.ic2eq;
        self.ic1eq = flush_denormal(tanh_sat_f64(next_ic1 * 0.25) * 4.0);
        self.ic2eq = flush_denormal(tanh_sat_f64(next_ic2 * 0.25) * 4.0);
        flush_denormal(v2)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DynamicResonantLpfDsp {
    config: DynamicResonantLpfConfig,
    attack_coeff: f64,
    release_coeff: f64,
    damping_k: f64,
    log2_ratio: f64,
    output_gain_linear: f64,
    drive_factor: f64,
    max_safe_cutoff_hz: f64,
    envelopes: [EnvelopeState; 2],
    filters: [SvfChannelState; 2],
    last_env_norm: f64,
    last_cutoff_hz: [f64; 2],
    peak_input: f64,
    peak_output: f64,
    saturated_samples: u64,
}

impl DynamicResonantLpfDsp {
    pub fn new(config: DynamicResonantLpfConfig) -> Result<Self, DynamicResonantLpfError> {
        config.validate()?;
        let mut instance = Self {
            config,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            damping_k: 2.0,
            log2_ratio: 0.0,
            output_gain_linear: 1.0,
            drive_factor: 1.0,
            max_safe_cutoff_hz: max_cutoff_for_sample_rate(config.sample_rate_hz),
            envelopes: [EnvelopeState::cleared(); 2],
            filters: [SvfChannelState::cleared(); 2],
            last_env_norm: 0.0,
            last_cutoff_hz: [config.min_cutoff_hz; 2],
            peak_input: 0.0,
            peak_output: 0.0,
            saturated_samples: 0,
        };
        instance.recompute_coefficients();
        instance.reset();
        Ok(instance)
    }

    pub fn set_config(
        &mut self,
        config: DynamicResonantLpfConfig,
    ) -> Result<(), DynamicResonantLpfError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    #[must_use]
    pub fn config(&self) -> DynamicResonantLpfConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.envelopes[0].reset();
        self.envelopes[1].reset();
        self.filters[0].reset();
        self.filters[1].reset();
        self.last_env_norm = 0.0;
        let base_cutoff = self.cutoff_for_envelope(0.0);
        self.last_cutoff_hz = [base_cutoff; 2];
        self.peak_input = 0.0;
        self.peak_output = 0.0;
        self.saturated_samples = 0;
    }

    #[must_use]
    pub fn cutoff_for_envelope(&self, env_norm: f64) -> f64 {
        let clamped_env = if env_norm.is_finite() {
            clamp_f64(env_norm, 0.0, 1.0)
        } else {
            0.0
        };
        let modulated = match self.config.direction {
            SweepDirection::Up => clamped_env,
            SweepDirection::Down => 1.0 - clamped_env,
        };
        let freq = self.config.min_cutoff_hz * pow2_f64(modulated * self.log2_ratio);
        clamp_f64(freq, self.config.min_cutoff_hz, self.max_safe_cutoff_hz)
    }

    #[must_use]
    pub fn magnitude_response_at_hz(&self, freq_hz: f64, cutoff_hz: f64) -> f64 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 || !cutoff_hz.is_finite() || cutoff_hz <= 0.0 {
            return 0.0;
        }
        let fc = clamp_f64(cutoff_hz, MIN_CUTOFF_HZ, self.max_safe_cutoff_hz);
        let ratio = freq_hz / fc;
        let r2 = ratio * ratio;
        let one_minus_r2 = 1.0 - r2;
        let damp_term = self.damping_k * ratio;
        let denom = sqrt_f64(one_minus_r2 * one_minus_r2 + damp_term * damp_term);
        if denom < DENORMAL_FLOOR {
            1.0
        } else {
            1.0 / denom
        }
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        let (left, _) = self.process_stereo_frame(input, input);
        left
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_mono_sample(*sample);
        }
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_input_f32(left);
        let in_r = sanitize_input_f32(right);
        let frame_in_peak = max_f64(in_l.abs(), in_r.abs());
        if frame_in_peak > self.peak_input {
            self.peak_input = frame_in_peak;
        }

        if self.config.bypassed {
            if frame_in_peak > self.peak_output {
                self.peak_output = frame_in_peak;
            }
            return (in_l as f32, in_r as f32);
        }

        let (env_l, env_r) = if self.config.stereo_link {
            let linked = max_f64(in_l.abs(), in_r.abs());
            let env = self.envelopes[0].tick(
                linked,
                self.config.detector_mode,
                self.config.sensitivity,
                self.attack_coeff,
                self.release_coeff,
            );
            self.envelopes[1] = self.envelopes[0];
            (env, env)
        } else {
            let l = self.envelopes[0].tick(
                in_l,
                self.config.detector_mode,
                self.config.sensitivity,
                self.attack_coeff,
                self.release_coeff,
            );
            let r = self.envelopes[1].tick(
                in_r,
                self.config.detector_mode,
                self.config.sensitivity,
                self.attack_coeff,
                self.release_coeff,
            );
            (l, r)
        };

        self.last_env_norm = max_f64(env_l, env_r);
        let cutoff_l = self.cutoff_for_envelope(env_l);
        let cutoff_r = self.cutoff_for_envelope(env_r);
        self.last_cutoff_hz = [cutoff_l, cutoff_r];

        let driven_l = self.apply_drive(in_l);
        let driven_r = self.apply_drive(in_r);

        let g_l = tan_warp_f64(PI * cutoff_l / self.config.sample_rate_hz);
        let g_r = if self.config.stereo_link {
            g_l
        } else {
            tan_warp_f64(PI * cutoff_r / self.config.sample_rate_hz)
        };

        let wet_l = self.filters[0].tick_lowpass(driven_l, g_l, self.damping_k);
        let wet_r = self.filters[1].tick_lowpass(driven_r, g_r, self.damping_k);

        let mix = self.config.dry_wet_mix;
        let dry_mix = 1.0 - mix;
        let out_l = flush_denormal((in_l * dry_mix + wet_l * mix) * self.output_gain_linear);
        let out_r = flush_denormal((in_r * dry_mix + wet_r * mix) * self.output_gain_linear);

        let frame_out_peak = max_f64(out_l.abs(), out_r.abs());
        if frame_out_peak > self.peak_output {
            self.peak_output = frame_out_peak;
        }

        (out_l as f32, out_r as f32)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DynamicResonantLpfError> {
        if left.len() != right.len() {
            return Err(DynamicResonantLpfError::InvalidBufferShape);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), DynamicResonantLpfError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(DynamicResonantLpfError::InvalidBufferShape);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (out_l, out_r) = self.process_stereo_frame(buffer[idx], buffer[idx + 1]);
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }

    #[must_use]
    pub fn telemetry(&self) -> DynamicResonantLpfTelemetry {
        DynamicResonantLpfTelemetry {
            envelope_level: self.last_env_norm as f32,
            cutoff_left_hz: self.last_cutoff_hz[0] as f32,
            cutoff_right_hz: self.last_cutoff_hz[1] as f32,
            peak_input: self.peak_input as f32,
            peak_output: self.peak_output as f32,
            saturated_samples: self.saturated_samples,
        }
    }

    fn apply_drive(&mut self, sample: f64) -> f64 {
        if self.config.drive <= 0.0 {
            return sample;
        }
        let pre = sample * self.drive_factor;
        if pre.abs() > 0.95 {
            self.saturated_samples = self.saturated_samples.saturating_add(1);
        }
        tanh_sat_f64(pre) / tanh_sat_f64(self.drive_factor)
    }

    fn recompute_coefficients(&mut self) {
        self.max_safe_cutoff_hz = max_cutoff_for_sample_rate(self.config.sample_rate_hz);
        let attack_samples = self.config.attack_ms * 0.001 * self.config.sample_rate_hz;
        let release_samples = self.config.release_ms * 0.001 * self.config.sample_rate_hz;
        self.attack_coeff = exp_f64(-1.0 / max_f64(attack_samples, 1.0));
        self.release_coeff = exp_f64(-1.0 / max_f64(release_samples, 1.0));
        self.damping_k = 2.0 - 1.92 * self.config.resonance;
        let ratio = self.config.max_cutoff_hz / self.config.min_cutoff_hz;
        self.log2_ratio = ln_f64(max_f64(ratio, 1.0)) / LN_2;
        self.output_gain_linear = db_to_linear_f64(self.config.output_gain_db);
        self.drive_factor = 1.0 + self.config.drive * 2.5;
    }
}

fn max_cutoff_for_sample_rate(sample_rate_hz: f64) -> f64 {
    if !sample_rate_hz.is_finite() {
        return MAX_CUTOFF_LIMIT_HZ;
    }
    min_f64(sample_rate_hz * NYQUIST_GUARD_RATIO, MAX_CUTOFF_LIMIT_HZ)
}

fn sanitize_input_f32(value: f32) -> f64 {
    let v = f64::from(value);
    if !v.is_finite() || v.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        clamp_f64(v, -16.0, 16.0)
    }
}

fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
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

fn round_to_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 1e-30 {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + 0x1ff8_0000_0000_0000_u64;
    let mut y = f64::from_bits(guess_bits);
    if !y.is_finite() || y <= 0.0 {
        y = x;
    }
    let mut iter = 0;
    while iter < 8 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 1.0;
    }
    let clamped = clamp_f64(x, -80.0, 80.0);
    let k = round_to_i64(clamped / LN_2);
    let r = clamped - (k as f64) * LN_2;
    let mut poly = 1.0;
    let mut term = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        poly += term;
        n += 1;
    }
    let exp_bits = ((1023_i64 + k) as u64) << 52;
    poly * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff_u64) | 0x3ff0_0000_0000_0000_u64;
    let mut m = f64::from_bits(mant_bits);
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = t;
    let mut denom = 3;
    while denom <= 13 {
        power *= t2;
        sum += power / (denom as f64);
        denom += 2;
    }
    (exp as f64) * LN_2 + 2.0 * sum
}

fn pow2_f64(x: f64) -> f64 {
    exp_f64(x * LN_2)
}

fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(clamp_f64(db, -96.0, 36.0) * 0.05 * LN_10)
}

fn sin_cos_first_quadrant(x: f64) -> (f64, f64) {
    let swapped = x > FRAC_PI_4;
    let u = if swapped { FRAC_PI_2 - x } else { x };
    let u2 = u * u;
    let sin_u = u
        * (1.0
            - u2 / 6.0
                * (1.0
                    - u2 / 20.0
                        * (1.0
                            - u2 / 42.0
                                * (1.0 - u2 / 72.0 * (1.0 - u2 / 110.0 * (1.0 - u2 / 156.0))))));
    let cos_u = 1.0
        - u2 / 2.0
            * (1.0
                - u2 / 12.0
                    * (1.0
                        - u2 / 30.0 * (1.0 - u2 / 56.0 * (1.0 - u2 / 90.0 * (1.0 - u2 / 132.0)))));
    if swapped {
        (cos_u, sin_u)
    } else {
        (sin_u, cos_u)
    }
}

fn tan_warp_f64(theta: f64) -> f64 {
    let clamped = clamp_f64(theta, 1e-6, 0.48 * PI);
    let (s, c) = sin_cos_first_quadrant(clamped);
    if c.abs() < DENORMAL_FLOOR { 1.0 } else { s / c }
}

fn tanh_sat_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 3.0 {
        1.0
    } else if x <= -3.0 {
        -1.0
    } else {
        let x2 = x * x;
        x * (27.0 + x2) / (27.0 + 9.0 * x2)
    }
}
