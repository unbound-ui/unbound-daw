#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const FRAC_PI_2: f32 = core::f32::consts::FRAC_PI_2;
const LN_10_OVER_20: f32 = 0.115_129_255;
const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MIN_CROSSOVER_HZ: f32 = 120.0;
const MAX_CROSSOVER_HZ: f32 = 6_000.0;
const MIN_RATE_HZ: f32 = 0.1;
const MAX_RATE_HZ: f32 = 20.0;
const MAX_BIAS_OFFSET: f32 = 0.8;
const MIN_OUTPUT_GAIN_DB: f32 = -24.0;
const MAX_OUTPUT_GAIN_DB: f32 = 12.0;
const LR2_DAMPING: f32 = 2.0;
const DC_BLOCK_HZ: f32 = 10.0;
const PARAM_SMOOTH_MS: f32 = 12.0;
const ENV_ATTACK_MS: f32 = 8.0;
const ENV_RELEASE_MS: f32 = 160.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TremoloError {
    InvalidSampleRate,
    InvalidCrossoverHz,
    InvalidRateHz,
    InvalidDepth,
    InvalidPhaseDeg,
    InvalidBiasOffset,
    InvalidDrive,
    InvalidMix,
    InvalidOutputGainDb,
    InvalidAutoDepthSens,
    BufferLengthMismatch,
}

impl TremoloError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须位于 8000.0 至 384000.0 Hz 之间且为有限值",
            Self::InvalidCrossoverHz => {
                "分频点频率必须位于 120.0 至 6000.0 Hz 之间且小于奈奎斯特频率的 0.45 倍"
            }
            Self::InvalidRateHz => "颤音速率必须位于 0.1 至 20.0 Hz 之间且为有限值",
            Self::InvalidDepth => "调制深度必须位于 0.0 至 1.0 之间且为有限值",
            Self::InvalidPhaseDeg => "相位偏移必须位于 0.0 至 360.0 度之间且为有限值",
            Self::InvalidBiasOffset => "谐波偏置量必须位于 -0.8 至 0.8 之间且为有限值",
            Self::InvalidDrive => "驱动饱和度必须位于 0.0 至 1.0 之间且为有限值",
            Self::InvalidMix => "干湿混合比例必须位于 0.0 至 1.0 之间且为有限值",
            Self::InvalidOutputGainDb => "输出增益必须位于 -24.0 至 12.0 dB 之间且为有限值",
            Self::InvalidAutoDepthSens => "动态包络灵敏度必须位于 0.0 至 1.0 之间且为有限值",
            Self::BufferLengthMismatch => "左右声道输入与输出缓冲区长度必须一致",
        }
    }
}

impl fmt::Display for TremoloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LfoWaveform {
    #[default]
    Sine,
    Triangle,
    AsymmetricTube,
    SoftSquare,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicBiasTremoloConfig {
    pub rate_hz: f32,
    pub depth_low: f32,
    pub depth_high: f32,
    pub crossover_hz: f32,
    pub harmonic_phase_deg: f32,
    pub stereo_phase_deg: f32,
    pub bias_offset: f32,
    pub drive: f32,
    pub mix: f32,
    pub output_gain_db: f32,
    pub auto_depth_sens: f32,
    pub waveform: LfoWaveform,
}

impl Default for HarmonicBiasTremoloConfig {
    fn default() -> Self {
        Self {
            rate_hz: 4.2,
            depth_low: 0.75,
            depth_high: 0.75,
            crossover_hz: 850.0,
            harmonic_phase_deg: 180.0,
            stereo_phase_deg: 90.0,
            bias_offset: 0.15,
            drive: 0.35,
            mix: 1.0,
            output_gain_db: 0.0,
            auto_depth_sens: 0.0,
            waveform: LfoWaveform::Sine,
        }
    }
}

impl HarmonicBiasTremoloConfig {
    pub fn validate(&self, sample_rate: f32) -> Result<(), TremoloError> {
        validate_sample_rate(sample_rate)?;
        let max_fc = (sample_rate * 0.5 * 0.45).min(MAX_CROSSOVER_HZ);
        if !self.crossover_hz.is_finite()
            || self.crossover_hz < MIN_CROSSOVER_HZ
            || self.crossover_hz > max_fc
        {
            return Err(TremoloError::InvalidCrossoverHz);
        }
        if !self.rate_hz.is_finite() || self.rate_hz < MIN_RATE_HZ || self.rate_hz > MAX_RATE_HZ {
            return Err(TremoloError::InvalidRateHz);
        }
        if !is_unit(self.depth_low) || !is_unit(self.depth_high) {
            return Err(TremoloError::InvalidDepth);
        }
        if !self.harmonic_phase_deg.is_finite()
            || self.harmonic_phase_deg < 0.0
            || self.harmonic_phase_deg > 360.0
        {
            return Err(TremoloError::InvalidPhaseDeg);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > 360.0
        {
            return Err(TremoloError::InvalidPhaseDeg);
        }
        if !self.bias_offset.is_finite()
            || self.bias_offset < -MAX_BIAS_OFFSET
            || self.bias_offset > MAX_BIAS_OFFSET
        {
            return Err(TremoloError::InvalidBiasOffset);
        }
        if !is_unit(self.drive) {
            return Err(TremoloError::InvalidDrive);
        }
        if !is_unit(self.mix) {
            return Err(TremoloError::InvalidMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(TremoloError::InvalidOutputGainDb);
        }
        if !is_unit(self.auto_depth_sens) {
            return Err(TremoloError::InvalidAutoDepthSens);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TremoloTelemetry {
    pub lfo_low_left: f32,
    pub lfo_high_left: f32,
    pub lfo_low_right: f32,
    pub lfo_high_right: f32,
    pub gain_low_left: f32,
    pub gain_high_left: f32,
    pub env_level: f32,
    pub peak_out: f32,
}

#[derive(Debug, Clone, Copy, Default)]
struct SvfCrossover {
    ic1eq: f32,
    ic2eq: f32,
}

impl SvfCrossover {
    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    fn process(&mut self, input: f32, a1: f32, a2: f32, a3: f32, k: f32) -> (f32, f32) {
        let v3 = input - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        let lp = v2;
        let hp = input - k * v1 - v2;
        (lp, hp)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct DcBlocker {
    prev_in: f32,
    prev_out: f32,
}

impl DcBlocker {
    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f32, coeff: f32) -> f32 {
        let out = input - self.prev_in + coeff * self.prev_out;
        self.prev_in = input;
        self.prev_out = sanitize_finite(out);
        self.prev_out
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DualBandHarmonicBiasTremolo {
    sample_rate: f32,
    config: HarmonicBiasTremoloConfig,
    lfo_phase: f32,
    smooth_coeff: f32,
    env_attack_coeff: f32,
    env_release_coeff: f32,
    dc_coeff: f32,
    env_level: f32,
    smoothed_depth_low: f32,
    smoothed_depth_high: f32,
    smoothed_bias: f32,
    smoothed_drive: f32,
    smoothed_mix: f32,
    smoothed_gain_lin: f32,
    smoothed_crossover_hz: f32,
    svf_a1: f32,
    svf_a2: f32,
    svf_a3: f32,
    split_left: SvfCrossover,
    split_right: SvfCrossover,
    dc_left: DcBlocker,
    dc_right: DcBlocker,
    telemetry: TremoloTelemetry,
}

impl DualBandHarmonicBiasTremolo {
    pub fn new(sample_rate: f32, config: HarmonicBiasTremoloConfig) -> Result<Self, TremoloError> {
        config.validate(sample_rate)?;
        let smooth_coeff = ms_to_one_pole_coeff(PARAM_SMOOTH_MS, sample_rate);
        let env_attack_coeff = ms_to_one_pole_coeff(ENV_ATTACK_MS, sample_rate);
        let env_release_coeff = ms_to_one_pole_coeff(ENV_RELEASE_MS, sample_rate);
        let dc_coeff = compute_dc_coeff(sample_rate);
        let (svf_a1, svf_a2, svf_a3) = compute_svf_coeffs(config.crossover_hz, sample_rate);
        let gain_lin = db_to_linear(config.output_gain_db);
        Ok(Self {
            sample_rate,
            config,
            lfo_phase: 0.0,
            smooth_coeff,
            env_attack_coeff,
            env_release_coeff,
            dc_coeff,
            env_level: 0.0,
            smoothed_depth_low: config.depth_low,
            smoothed_depth_high: config.depth_high,
            smoothed_bias: config.bias_offset,
            smoothed_drive: config.drive,
            smoothed_mix: config.mix,
            smoothed_gain_lin: gain_lin,
            smoothed_crossover_hz: config.crossover_hz,
            svf_a1,
            svf_a2,
            svf_a3,
            split_left: SvfCrossover::default(),
            split_right: SvfCrossover::default(),
            dc_left: DcBlocker::default(),
            dc_right: DcBlocker::default(),
            telemetry: TremoloTelemetry::default(),
        })
    }

    pub fn config(&self) -> HarmonicBiasTremoloConfig {
        self.config
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn telemetry(&self) -> TremoloTelemetry {
        self.telemetry
    }

    pub fn set_config(&mut self, config: HarmonicBiasTremoloConfig) -> Result<(), TremoloError> {
        config.validate(self.sample_rate)?;
        self.config = config;
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) -> Result<(), TremoloError> {
        self.config.validate(sample_rate)?;
        self.sample_rate = sample_rate;
        self.smooth_coeff = ms_to_one_pole_coeff(PARAM_SMOOTH_MS, sample_rate);
        self.env_attack_coeff = ms_to_one_pole_coeff(ENV_ATTACK_MS, sample_rate);
        self.env_release_coeff = ms_to_one_pole_coeff(ENV_RELEASE_MS, sample_rate);
        self.dc_coeff = compute_dc_coeff(sample_rate);
        let (a1, a2, a3) = compute_svf_coeffs(self.smoothed_crossover_hz, sample_rate);
        self.svf_a1 = a1;
        self.svf_a2 = a2;
        self.svf_a3 = a3;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.lfo_phase = 0.0;
        self.env_level = 0.0;
        self.smoothed_depth_low = self.config.depth_low;
        self.smoothed_depth_high = self.config.depth_high;
        self.smoothed_bias = self.config.bias_offset;
        self.smoothed_drive = self.config.drive;
        self.smoothed_mix = self.config.mix;
        self.smoothed_gain_lin = db_to_linear(self.config.output_gain_db);
        self.smoothed_crossover_hz = self.config.crossover_hz;
        let (a1, a2, a3) = compute_svf_coeffs(self.smoothed_crossover_hz, self.sample_rate);
        self.svf_a1 = a1;
        self.svf_a2 = a2;
        self.svf_a3 = a3;
        self.split_left.reset();
        self.split_right.reset();
        self.dc_left.reset();
        self.dc_right.reset();
        self.telemetry = TremoloTelemetry::default();
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_finite(left);
        let in_r = sanitize_finite(right);
        self.smooth_parameters();
        self.update_envelope(in_l, in_r);

        let depth_scale =
            clamp_unit(1.0 - self.config.auto_depth_sens * (self.env_level * 1.4).min(0.85));
        let eff_depth_low = self.smoothed_depth_low * depth_scale;
        let eff_depth_high = self.smoothed_depth_high * depth_scale;

        let harm_offset = self.config.harmonic_phase_deg / 360.0;
        let stereo_offset = self.config.stereo_phase_deg / 360.0;

        let lfo_ll = eval_lfo(self.config.waveform, self.lfo_phase);
        let lfo_hl = eval_lfo(
            self.config.waveform,
            wrap_phase_unit(self.lfo_phase + harm_offset),
        );
        let lfo_lr = eval_lfo(
            self.config.waveform,
            wrap_phase_unit(self.lfo_phase + stereo_offset),
        );
        let lfo_hr = eval_lfo(
            self.config.waveform,
            wrap_phase_unit(self.lfo_phase + stereo_offset + harm_offset),
        );

        let gain_ll = lfo_to_gain(lfo_ll, eff_depth_low);
        let gain_hl = lfo_to_gain(lfo_hl, eff_depth_high);
        let gain_lr = lfo_to_gain(lfo_lr, eff_depth_low);
        let gain_hr = lfo_to_gain(lfo_hr, eff_depth_high);

        let (lp_l, hp_l) =
            self.split_left
                .process(in_l, self.svf_a1, self.svf_a2, self.svf_a3, LR2_DAMPING);
        let (lp_r, hp_r) =
            self.split_right
                .process(in_r, self.svf_a1, self.svf_a2, self.svf_a3, LR2_DAMPING);

        let mod_ll = harmonic_bias_stage(
            lp_l * gain_ll,
            self.smoothed_bias,
            lfo_ll,
            self.smoothed_drive,
        );
        let mod_hl = harmonic_bias_stage(
            hp_l * gain_hl,
            self.smoothed_bias,
            lfo_hl,
            self.smoothed_drive,
        );
        let mod_lr = harmonic_bias_stage(
            lp_r * gain_lr,
            self.smoothed_bias,
            lfo_lr,
            self.smoothed_drive,
        );
        let mod_hr = harmonic_bias_stage(
            hp_r * gain_hr,
            self.smoothed_bias,
            lfo_hr,
            self.smoothed_drive,
        );

        let wet_l = if self.smoothed_drive > 0.000_1 {
            self.dc_left.process(mod_ll - mod_hl, self.dc_coeff)
        } else {
            self.dc_left.reset();
            mod_ll - mod_hl
        };
        let wet_r = if self.smoothed_drive > 0.000_1 {
            self.dc_right.process(mod_lr - mod_hr, self.dc_coeff)
        } else {
            self.dc_right.reset();
            mod_lr - mod_hr
        };

        let out_l = sanitize_finite(
            (in_l * (1.0 - self.smoothed_mix) + wet_l * self.smoothed_mix) * self.smoothed_gain_lin,
        );
        let out_r = sanitize_finite(
            (in_r * (1.0 - self.smoothed_mix) + wet_r * self.smoothed_mix) * self.smoothed_gain_lin,
        );

        self.lfo_phase = wrap_phase_unit(self.lfo_phase + self.config.rate_hz / self.sample_rate);
        let peak = out_l.abs().max(out_r.abs());
        self.telemetry = TremoloTelemetry {
            lfo_low_left: lfo_ll,
            lfo_high_left: lfo_hl,
            lfo_low_right: lfo_lr,
            lfo_high_right: lfo_hr,
            gain_low_left: gain_ll,
            gain_high_left: gain_hl,
            env_level: self.env_level,
            peak_out: peak,
        };
        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), TremoloError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(TremoloError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < len {
            let (l, r) = self.process_frame(in_left[idx], in_right[idx]);
            out_left[idx] = l;
            out_right[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    fn smooth_parameters(&mut self) {
        let c = self.smooth_coeff;
        let inv = 1.0 - c;
        self.smoothed_depth_low = self.smoothed_depth_low * c + self.config.depth_low * inv;
        self.smoothed_depth_high = self.smoothed_depth_high * c + self.config.depth_high * inv;
        self.smoothed_bias = self.smoothed_bias * c + self.config.bias_offset * inv;
        self.smoothed_drive = self.smoothed_drive * c + self.config.drive * inv;
        self.smoothed_mix = self.smoothed_mix * c + self.config.mix * inv;
        let target_gain = db_to_linear(self.config.output_gain_db);
        self.smoothed_gain_lin = self.smoothed_gain_lin * c + target_gain * inv;
        let prev_fc = self.smoothed_crossover_hz;
        self.smoothed_crossover_hz =
            self.smoothed_crossover_hz * c + self.config.crossover_hz * inv;
        if (self.smoothed_crossover_hz - prev_fc).abs() > 0.05 {
            let (a1, a2, a3) = compute_svf_coeffs(self.smoothed_crossover_hz, self.sample_rate);
            self.svf_a1 = a1;
            self.svf_a2 = a2;
            self.svf_a3 = a3;
        }
    }

    fn update_envelope(&mut self, left: f32, right: f32) {
        let abs_peak = left.abs().max(right.abs());
        let coeff = if abs_peak > self.env_level {
            self.env_attack_coeff
        } else {
            self.env_release_coeff
        };
        self.env_level = self.env_level * coeff + abs_peak * (1.0 - coeff);
    }
}

fn validate_sample_rate(sample_rate: f32) -> Result<(), TremoloError> {
    if !sample_rate.is_finite() || !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
        return Err(TremoloError::InvalidSampleRate);
    }
    Ok(())
}

fn is_unit(x: f32) -> bool {
    x.is_finite() && (0.0..=1.0).contains(&x)
}

fn clamp_unit(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

fn sanitize_finite(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn wrap_phase_unit(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let mut p = phase - (phase as i32) as f32;
    if p < 0.0 {
        p += 1.0;
    }
    if p >= 1.0 {
        p -= 1.0;
    }
    p
}

fn eval_lfo(waveform: LfoWaveform, phase: f32) -> f32 {
    let p = wrap_phase_unit(phase);
    match waveform {
        LfoWaveform::Sine => sin_approx(p * TAU),
        LfoWaveform::Triangle => {
            if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            }
        }
        LfoWaveform::AsymmetricTube => {
            let s = sin_approx(p * TAU);
            let h2 = 0.22 * sin_approx(p * TAU * 2.0 - FRAC_PI_2);
            (s + h2).clamp(-1.0, 1.0)
        }
        LfoWaveform::SoftSquare => tanh_approx(sin_approx(p * TAU) * 3.2),
    }
}

fn lfo_to_gain(lfo: f32, depth: f32) -> f32 {
    let unipolar = 0.5 * (lfo + 1.0);
    1.0 - depth * (1.0 - unipolar)
}

fn harmonic_bias_stage(input: f32, bias_offset: f32, lfo: f32, drive: f32) -> f32 {
    if drive <= 0.000_1 {
        return input;
    }
    let gain = 1.0 + drive * 2.6;
    let dynamic_bias = bias_offset * (0.65 + 0.35 * lfo) * drive;
    let shaped = tanh_approx(input * gain + dynamic_bias);
    let baseline = tanh_approx(dynamic_bias);
    let norm = 1.0 / (gain * (1.0 - baseline * baseline).max(0.25));
    (shaped - baseline) * norm
}

fn compute_svf_coeffs(crossover_hz: f32, sample_rate: f32) -> (f32, f32, f32) {
    let fc = crossover_hz.clamp(MIN_CROSSOVER_HZ, sample_rate * 0.45);
    let g = tan_approx((PI * fc / sample_rate).clamp(0.000_1, 1.35));
    let a1 = 1.0 / (1.0 + g * (g + LR2_DAMPING));
    let a2 = g * a1;
    let a3 = g * a2;
    (a1, a2, a3)
}

fn compute_dc_coeff(sample_rate: f32) -> f32 {
    let arg = -TAU * DC_BLOCK_HZ / sample_rate;
    exp_approx(arg).clamp(0.9, 0.999_9)
}

fn ms_to_one_pole_coeff(ms: f32, sample_rate: f32) -> f32 {
    let tau_samples = (ms * 0.001 * sample_rate).max(1.0);
    exp_approx(-1.0 / tau_samples).clamp(0.0, 0.999_95)
}

fn sin_approx(radians: f32) -> f32 {
    let mut x = radians;
    while x > PI {
        x -= TAU;
    }
    while x < -PI {
        x += TAU;
    }
    if x > FRAC_PI_2 {
        x = PI - x;
    } else if x < -FRAC_PI_2 {
        x = -PI - x;
    }
    let x2 = x * x;
    x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5_040.0 - x2 / 362_880.0))))
}

fn cos_approx(radians: f32) -> f32 {
    sin_approx(radians + FRAC_PI_2)
}

fn tan_approx(radians: f32) -> f32 {
    let s = sin_approx(radians);
    let c = cos_approx(radians);
    let safe_c = if c.abs() < 1.0e-5 {
        if c < 0.0 { -1.0e-5 } else { 1.0e-5 }
    } else {
        c
    };
    s / safe_c
}

fn tanh_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-3.0, 3.0);
    let x2 = clamped * clamped;
    (clamped * (27.0 + x2) / (27.0 + 9.0 * x2)).clamp(-1.0, 1.0)
}

fn exp_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let xc = x.clamp(-20.0, 20.0);
    let n = 6;
    let scaled = xc / ((1u32 << n) as f32);
    let mut y = 1.0 + scaled + 0.5 * scaled * scaled + (scaled * scaled * scaled) / 6.0;
    let mut i = 0;
    while i < n {
        y *= y;
        i += 1;
    }
    y
}

fn db_to_linear(db: f32) -> f32 {
    exp_approx(db * LN_10_OVER_20)
}

#[cfg(test)]
mod tests;
