#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f64::consts::{LN_2, LN_10, PI, SQRT_2};
use core::fmt;

const SQRT_1_2: f64 = 1.0 / SQRT_2;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 10.0;
const MAX_CUTOFF_HZ_ABS: f64 = 2_000.0;
const MAX_CUTOFF_NYQUIST_RATIO: f64 = 0.45;
const MIN_FILTER_Q: f64 = 0.1;
const MAX_FILTER_Q: f64 = 4.0;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 12.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const METER_FLOOR_DB: f64 = -120.0;
const METER_FLOOR_LINEAR: f64 = 1.0e-6;
const HALF_PI: f64 = PI * 0.5;
const QUARTER_PI: f64 = PI * 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsMatrixMode {
    Orthogonal,
    UnityGain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EllipticSlope {
    FirstOrder6dB,
    SecondOrder12dB,
    ThirdOrder18dB,
    FourthOrder24dB,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EllipticPreset {
    VinylCutting,
    ClubBassTight,
    GentleMaster,
    AcousticPreserve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EllipticMonoMakerError {
    InvalidSampleRate,
    InvalidCutoffHz,
    InvalidFilterQ,
    InvalidMonoAmount,
    InvalidGainDb,
    InvalidSmoothingMs,
    ChannelLengthMismatch,
    OddInterleavedLength,
}

impl EllipticMonoMakerError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000.0..=384000.0 Hz 范围内",
            Self::InvalidCutoffHz => {
                "低频收单截止频率必须为有限正数且位于 10.0..=min(2000.0, 0.45 * 采样率) Hz 范围内"
            }
            Self::InvalidFilterQ => "滤波器 Q 值必须为有限正数且位于 0.1..=4.0 范围内",
            Self::InvalidMonoAmount => "低频收单混合量必须为有限值且位于 0.0..=1.0 范围内",
            Self::InvalidGainDb => "增益微调值必须为有限值且位于 -24.0..=12.0 dB 范围内",
            Self::InvalidSmoothingMs => "参数平滑时间必须为有限非负值且位于 0.0..=500.0 ms 范围内",
            Self::ChannelLengthMismatch => "左右声道缓冲区长度不一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for EllipticMonoMakerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Error for EllipticMonoMakerError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EllipticMonoMakerConfig {
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
    pub slope: EllipticSlope,
    pub filter_q: f64,
    pub mono_amount: f64,
    pub matrix_mode: MsMatrixMode,
    pub mid_gain_db: f64,
    pub side_gain_db: f64,
    pub smoothing_ms: f64,
    pub bypass: bool,
}

impl EllipticMonoMakerConfig {
    pub fn default_mastering(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            cutoff_hz: 100.0,
            slope: EllipticSlope::FourthOrder24dB,
            filter_q: SQRT_1_2,
            mono_amount: 1.0,
            matrix_mode: MsMatrixMode::Orthogonal,
            mid_gain_db: 0.0,
            side_gain_db: 0.0,
            smoothing_ms: 10.0,
            bypass: false,
        }
    }

    pub fn from_preset(preset: EllipticPreset, sample_rate_hz: f64) -> Self {
        match preset {
            EllipticPreset::VinylCutting => Self {
                sample_rate_hz,
                cutoff_hz: 150.0,
                slope: EllipticSlope::FourthOrder24dB,
                filter_q: SQRT_1_2,
                mono_amount: 1.0,
                matrix_mode: MsMatrixMode::Orthogonal,
                mid_gain_db: 0.0,
                side_gain_db: 0.0,
                smoothing_ms: 10.0,
                bypass: false,
            },
            EllipticPreset::ClubBassTight => Self {
                sample_rate_hz,
                cutoff_hz: 120.0,
                slope: EllipticSlope::FourthOrder24dB,
                filter_q: SQRT_1_2,
                mono_amount: 1.0,
                matrix_mode: MsMatrixMode::Orthogonal,
                mid_gain_db: 0.0,
                side_gain_db: 0.0,
                smoothing_ms: 10.0,
                bypass: false,
            },
            EllipticPreset::GentleMaster => Self {
                sample_rate_hz,
                cutoff_hz: 85.0,
                slope: EllipticSlope::SecondOrder12dB,
                filter_q: SQRT_1_2,
                mono_amount: 0.85,
                matrix_mode: MsMatrixMode::Orthogonal,
                mid_gain_db: 0.0,
                side_gain_db: 0.0,
                smoothing_ms: 15.0,
                bypass: false,
            },
            EllipticPreset::AcousticPreserve => Self {
                sample_rate_hz,
                cutoff_hz: 60.0,
                slope: EllipticSlope::FirstOrder6dB,
                filter_q: SQRT_1_2,
                mono_amount: 0.7,
                matrix_mode: MsMatrixMode::Orthogonal,
                mid_gain_db: 0.0,
                side_gain_db: 0.0,
                smoothing_ms: 20.0,
                bypass: false,
            },
        }
    }

    pub fn validate(&self) -> Result<(), EllipticMonoMakerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(EllipticMonoMakerError::InvalidSampleRate);
        }
        let max_cutoff = min_f64(
            MAX_CUTOFF_HZ_ABS,
            self.sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO,
        );
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > max_cutoff
        {
            return Err(EllipticMonoMakerError::InvalidCutoffHz);
        }
        if !self.filter_q.is_finite()
            || self.filter_q < MIN_FILTER_Q
            || self.filter_q > MAX_FILTER_Q
        {
            return Err(EllipticMonoMakerError::InvalidFilterQ);
        }
        if !self.mono_amount.is_finite() || self.mono_amount < 0.0 || self.mono_amount > 1.0 {
            return Err(EllipticMonoMakerError::InvalidMonoAmount);
        }
        if !self.mid_gain_db.is_finite()
            || self.mid_gain_db < MIN_GAIN_DB
            || self.mid_gain_db > MAX_GAIN_DB
            || !self.side_gain_db.is_finite()
            || self.side_gain_db < MIN_GAIN_DB
            || self.side_gain_db > MAX_GAIN_DB
        {
            return Err(EllipticMonoMakerError::InvalidGainDb);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(EllipticMonoMakerError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EllipticMeters {
    pub mid_rms_db: f64,
    pub side_rms_db: f64,
    pub side_attenuation_db: f64,
    pub stereo_correlation: f64,
    pub low_band_correlation: f64,
    pub peak_in_abs: f64,
    pub peak_out_abs: f64,
}

impl EllipticMeters {
    fn silent() -> Self {
        Self {
            mid_rms_db: METER_FLOOR_DB,
            side_rms_db: METER_FLOOR_DB,
            side_attenuation_db: 0.0,
            stereo_correlation: 1.0,
            low_band_correlation: 1.0,
            peak_in_abs: 0.0,
            peak_out_abs: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct OnePoleHighPass {
    a1: f64,
    b0: f64,
    b1: f64,
    x1: f64,
    y1: f64,
}

impl OnePoleHighPass {
    fn identity() -> Self {
        Self {
            a1: 0.0,
            b0: 1.0,
            b1: 0.0,
            x1: 0.0,
            y1: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let k = tan_f64(PI * cutoff_hz / sample_rate_hz);
        let norm = 1.0 / (1.0 + k);
        self.b0 = norm;
        self.b1 = -norm;
        self.a1 = (k - 1.0) * norm;
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = flush_denormal(self.b0 * x + self.b1 * self.x1 - self.a1 * self.y1);
        self.x1 = flush_denormal(x);
        self.y1 = y;
        y
    }
}

#[derive(Clone, Copy, Debug)]
struct OnePoleLowPass {
    a1: f64,
    b0: f64,
    b1: f64,
    x1: f64,
    y1: f64,
}

impl OnePoleLowPass {
    fn identity() -> Self {
        Self {
            a1: 0.0,
            b0: 1.0,
            b1: 0.0,
            x1: 0.0,
            y1: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let k = tan_f64(PI * cutoff_hz / sample_rate_hz);
        let norm = 1.0 / (1.0 + k);
        self.b0 = k * norm;
        self.b1 = self.b0;
        self.a1 = (k - 1.0) * norm;
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = flush_denormal(self.b0 * x + self.b1 * self.x1 - self.a1 * self.y1);
        self.x1 = flush_denormal(x);
        self.y1 = y;
        y
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadHighPass {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadHighPass {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_params(&mut self, cutoff_hz: f64, q: f64, sample_rate_hz: f64) {
        let omega = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let cos_w = cos_f64(omega);
        let sin_w = sin_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let half_one_plus_cos = (1.0 + cos_w) * 0.5;
        self.b0 = half_one_plus_cos * inv_a0;
        self.b1 = -(1.0 + cos_w) * inv_a0;
        self.b2 = half_one_plus_cos * inv_a0;
        self.a1 = -2.0 * cos_w * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = flush_denormal(self.b0 * x + self.z1);
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        y
    }
}

#[derive(Clone, Copy, Debug)]
struct LinearSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl LinearSmoother {
    fn new(initial: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: 1.0,
        }
    }

    fn set_time_ms(&mut self, ms: f64, sample_rate_hz: f64) {
        if ms <= 0.0 {
            self.coeff = 1.0;
        } else {
            let tau_samples = sample_rate_hz * ms * 0.001;
            self.coeff = 1.0 - exp_f64(-1.0 / tau_samples);
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
        if self.coeff >= 1.0 {
            self.current = target;
        }
    }

    fn snap_to_target(&mut self) {
        self.current = self.target;
    }

    fn next(&mut self) -> f64 {
        let delta = self.target - self.current;
        if abs_f64(delta) < 1.0e-12 {
            self.current = self.target;
        } else {
            self.current += delta * self.coeff;
        }
        self.current
    }
}

#[derive(Clone, Debug)]
pub struct StereoMidSideEllipticMonoMaker {
    config: EllipticMonoMakerConfig,
    stage1_hp: OnePoleHighPass,
    stage1_bq: BiquadHighPass,
    stage2_bq: BiquadHighPass,
    low_corr_lp_l: OnePoleLowPass,
    low_corr_lp_r: OnePoleLowPass,
    mono_amount_smoother: LinearSmoother,
    mid_gain_smoother: LinearSmoother,
    side_gain_smoother: LinearSmoother,
    bypass_mix_smoother: LinearSmoother,
    meter_coeff: f64,
    mid_power: f64,
    side_raw_power: f64,
    side_out_power: f64,
    corr_ll: f64,
    corr_rr: f64,
    corr_lr: f64,
    low_corr_ll: f64,
    low_corr_rr: f64,
    low_corr_lr: f64,
    peak_in_abs: f64,
    peak_out_abs: f64,
}

impl StereoMidSideEllipticMonoMaker {
    pub fn new(config: EllipticMonoMakerConfig) -> Result<Self, EllipticMonoMakerError> {
        config.validate()?;
        let mut instance = Self {
            config,
            stage1_hp: OnePoleHighPass::identity(),
            stage1_bq: BiquadHighPass::identity(),
            stage2_bq: BiquadHighPass::identity(),
            low_corr_lp_l: OnePoleLowPass::identity(),
            low_corr_lp_r: OnePoleLowPass::identity(),
            mono_amount_smoother: LinearSmoother::new(config.mono_amount),
            mid_gain_smoother: LinearSmoother::new(db_to_linear(config.mid_gain_db)),
            side_gain_smoother: LinearSmoother::new(db_to_linear(config.side_gain_db)),
            bypass_mix_smoother: LinearSmoother::new(if config.bypass { 0.0 } else { 1.0 }),
            meter_coeff: 0.01,
            mid_power: 0.0,
            side_raw_power: 0.0,
            side_out_power: 0.0,
            corr_ll: 0.0,
            corr_rr: 0.0,
            corr_lr: 0.0,
            low_corr_ll: 0.0,
            low_corr_rr: 0.0,
            low_corr_lr: 0.0,
            peak_in_abs: 0.0,
            peak_out_abs: 0.0,
        };
        instance.recompute_coefficients();
        instance.snap_smoothers();
        Ok(instance)
    }

    pub fn config(&self) -> EllipticMonoMakerConfig {
        self.config
    }

    pub fn update_config(
        &mut self,
        config: EllipticMonoMakerConfig,
    ) -> Result<(), EllipticMonoMakerError> {
        config.validate()?;
        let sr_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-6;
        self.config = config;
        self.recompute_coefficients();
        if sr_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), EllipticMonoMakerError> {
        let mut next = self.config;
        next.cutoff_hz = cutoff_hz;
        self.update_config(next)
    }

    pub fn set_mono_amount(&mut self, mono_amount: f64) -> Result<(), EllipticMonoMakerError> {
        let mut next = self.config;
        next.mono_amount = mono_amount;
        self.update_config(next)
    }

    pub fn set_slope(&mut self, slope: EllipticSlope) {
        self.config.slope = slope;
        self.recompute_coefficients();
        self.stage1_hp.reset();
        self.stage1_bq.reset();
        self.stage2_bq.reset();
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
        self.bypass_mix_smoother
            .set_target(if bypass { 0.0 } else { 1.0 });
    }

    pub fn apply_preset(&mut self, preset: EllipticPreset) -> Result<(), EllipticMonoMakerError> {
        let next = EllipticMonoMakerConfig::from_preset(preset, self.config.sample_rate_hz);
        self.update_config(next)
    }

    pub fn reset(&mut self) {
        self.stage1_hp.reset();
        self.stage1_bq.reset();
        self.stage2_bq.reset();
        self.low_corr_lp_l.reset();
        self.low_corr_lp_r.reset();
        self.snap_smoothers();
        self.reset_meters();
    }

    pub fn reset_meters(&mut self) {
        self.mid_power = 0.0;
        self.side_raw_power = 0.0;
        self.side_out_power = 0.0;
        self.corr_ll = 0.0;
        self.corr_rr = 0.0;
        self.corr_lr = 0.0;
        self.low_corr_ll = 0.0;
        self.low_corr_rr = 0.0;
        self.low_corr_lr = 0.0;
        self.peak_in_abs = 0.0;
        self.peak_out_abs = 0.0;
    }

    pub fn meters(&self) -> EllipticMeters {
        if self.mid_power <= 0.0
            && self.side_out_power <= 0.0
            && self.peak_in_abs <= 0.0
            && self.peak_out_abs <= 0.0
        {
            return EllipticMeters::silent();
        }
        let mid_rms = sqrt_f64(max_f64(self.mid_power, 0.0));
        let side_rms = sqrt_f64(max_f64(self.side_out_power, 0.0));
        let side_raw_rms = sqrt_f64(max_f64(self.side_raw_power, 0.0));
        let side_attenuation_db = if side_raw_rms > METER_FLOOR_LINEAR {
            linear_to_db(side_rms) - linear_to_db(side_raw_rms)
        } else {
            0.0
        };
        let stereo_correlation = compute_correlation(self.corr_ll, self.corr_rr, self.corr_lr);
        let low_band_correlation =
            compute_correlation(self.low_corr_ll, self.low_corr_rr, self.low_corr_lr);
        EllipticMeters {
            mid_rms_db: linear_to_db(mid_rms),
            side_rms_db: linear_to_db(side_rms),
            side_attenuation_db,
            stereo_correlation,
            low_band_correlation,
            peak_in_abs: self.peak_in_abs,
            peak_out_abs: self.peak_out_abs,
        }
    }

    pub fn magnitude_response_side_db(&self, freq_hz: f64) -> f64 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return METER_FLOOR_DB;
        }
        let sr = self.config.sample_rate_hz;
        let clamped_freq = min_f64(freq_hz, sr * 0.499);
        let omega = 2.0 * PI * clamped_freq / sr;
        let cos_w = cos_f64(omega);
        let sin_w = sin_f64(omega);
        let (re, im) = match self.config.slope {
            EllipticSlope::FirstOrder6dB => one_pole_hp_response(&self.stage1_hp, cos_w, sin_w),
            EllipticSlope::SecondOrder12dB => biquad_hp_response(&self.stage1_bq, cos_w, sin_w),
            EllipticSlope::ThirdOrder18dB => {
                let (r1, i1) = one_pole_hp_response(&self.stage1_hp, cos_w, sin_w);
                let (r2, i2) = biquad_hp_response(&self.stage1_bq, cos_w, sin_w);
                complex_mul(r1, i1, r2, i2)
            }
            EllipticSlope::FourthOrder24dB => {
                let (r1, i1) = biquad_hp_response(&self.stage1_bq, cos_w, sin_w);
                let (r2, i2) = biquad_hp_response(&self.stage2_bq, cos_w, sin_w);
                complex_mul(r1, i1, r2, i2)
            }
        };
        let amount = self.config.mono_amount;
        let blend_re = (1.0 - amount) + amount * re;
        let blend_im = amount * im;
        let mag = sqrt_f64(blend_re * blend_re + blend_im * blend_im);
        let side_gain = db_to_linear(self.config.side_gain_db);
        linear_to_db(mag * side_gain)
    }

    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let peak_in = max_f64(abs_f64(in_l), abs_f64(in_r));
        if peak_in > self.peak_in_abs {
            self.peak_in_abs = peak_in;
        }

        let (mid_raw, side_raw) = encode_ms(in_l, in_r, self.config.matrix_mode);
        let side_hpf = match self.config.slope {
            EllipticSlope::FirstOrder6dB => self.stage1_hp.process(side_raw),
            EllipticSlope::SecondOrder12dB => self.stage1_bq.process(side_raw),
            EllipticSlope::ThirdOrder18dB => {
                let s1 = self.stage1_hp.process(side_raw);
                self.stage1_bq.process(s1)
            }
            EllipticSlope::FourthOrder24dB => {
                let s1 = self.stage1_bq.process(side_raw);
                self.stage2_bq.process(s1)
            }
        };

        let mono_amount = self.mono_amount_smoother.next();
        let mid_gain = self.mid_gain_smoother.next();
        let side_gain = self.side_gain_smoother.next();
        let wet_mix = self.bypass_mix_smoother.next();

        let side_blended = side_raw * (1.0 - mono_amount) + side_hpf * mono_amount;
        let mid_out = mid_raw * mid_gain;
        let side_out = side_blended * side_gain;

        let (wet_l, wet_r) = decode_ms(mid_out, side_out, self.config.matrix_mode);
        let out_l = flush_denormal(in_l * (1.0 - wet_mix) + wet_l * wet_mix);
        let out_r = flush_denormal(in_r * (1.0 - wet_mix) + wet_r * wet_mix);

        let peak_out = max_f64(abs_f64(out_l), abs_f64(out_r));
        if peak_out > self.peak_out_abs {
            self.peak_out_abs = peak_out;
        }

        let mc = self.meter_coeff;
        let one_minus_mc = 1.0 - mc;
        self.mid_power = one_minus_mc * self.mid_power + mc * (mid_out * mid_out);
        self.side_raw_power = one_minus_mc * self.side_raw_power + mc * (side_raw * side_raw);
        self.side_out_power = one_minus_mc * self.side_out_power + mc * (side_out * side_out);

        self.corr_ll = one_minus_mc * self.corr_ll + mc * (out_l * out_l);
        self.corr_rr = one_minus_mc * self.corr_rr + mc * (out_r * out_r);
        self.corr_lr = one_minus_mc * self.corr_lr + mc * (out_l * out_r);

        let low_l = self.low_corr_lp_l.process(out_l);
        let low_r = self.low_corr_lp_r.process(out_r);
        self.low_corr_ll = one_minus_mc * self.low_corr_ll + mc * (low_l * low_l);
        self.low_corr_rr = one_minus_mc * self.low_corr_rr + mc * (low_r * low_r);
        self.low_corr_lr = one_minus_mc * self.low_corr_lr + mc * (low_l * low_r);

        (out_l, out_r)
    }

    pub fn process_frame_f32(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_sample(left as f64, right as f64);
        (out_l as f32, out_r as f32)
    }

    pub fn process_stereo_slice_f64(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), EllipticMonoMakerError> {
        if left.len() != right.len() {
            return Err(EllipticMonoMakerError::ChannelLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_stereo_slice_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), EllipticMonoMakerError> {
        if left.len() != right.len() {
            return Err(EllipticMonoMakerError::ChannelLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame_f32(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_f32(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), EllipticMonoMakerError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(EllipticMonoMakerError::OddInterleavedLength);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (out_l, out_r) = self.process_frame_f32(buffer[idx], buffer[idx + 1]);
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }

    fn recompute_coefficients(&mut self) {
        let sr = self.config.sample_rate_hz;
        let fc = self.config.cutoff_hz;
        self.stage1_hp.set_cutoff(fc, sr);
        let stage_q = match self.config.slope {
            EllipticSlope::FourthOrder24dB => SQRT_1_2,
            EllipticSlope::FirstOrder6dB
            | EllipticSlope::SecondOrder12dB
            | EllipticSlope::ThirdOrder18dB => self.config.filter_q,
        };
        self.stage1_bq.set_params(fc, stage_q, sr);
        self.stage2_bq.set_params(fc, SQRT_1_2, sr);
        self.low_corr_lp_l.set_cutoff(fc, sr);
        self.low_corr_lp_r.set_cutoff(fc, sr);

        let smooth_ms = self.config.smoothing_ms;
        self.mono_amount_smoother.set_time_ms(smooth_ms, sr);
        self.mid_gain_smoother.set_time_ms(smooth_ms, sr);
        self.side_gain_smoother.set_time_ms(smooth_ms, sr);
        self.bypass_mix_smoother.set_time_ms(smooth_ms, sr);

        self.mono_amount_smoother
            .set_target(self.config.mono_amount);
        self.mid_gain_smoother
            .set_target(db_to_linear(self.config.mid_gain_db));
        self.side_gain_smoother
            .set_target(db_to_linear(self.config.side_gain_db));
        self.bypass_mix_smoother
            .set_target(if self.config.bypass { 0.0 } else { 1.0 });

        let meter_tau_samples = sr * 0.05;
        self.meter_coeff = 1.0 - exp_f64(-1.0 / meter_tau_samples);
    }

    fn snap_smoothers(&mut self) {
        self.mono_amount_smoother.snap_to_target();
        self.mid_gain_smoother.snap_to_target();
        self.side_gain_smoother.snap_to_target();
        self.bypass_mix_smoother.snap_to_target();
    }
}

fn encode_ms(left: f64, right: f64, mode: MsMatrixMode) -> (f64, f64) {
    match mode {
        MsMatrixMode::Orthogonal => ((left + right) * SQRT_1_2, (left - right) * SQRT_1_2),
        MsMatrixMode::UnityGain => ((left + right) * 0.5, (left - right) * 0.5),
    }
}

fn decode_ms(mid: f64, side: f64, mode: MsMatrixMode) -> (f64, f64) {
    match mode {
        MsMatrixMode::Orthogonal => ((mid + side) * SQRT_1_2, (mid - side) * SQRT_1_2),
        MsMatrixMode::UnityGain => (mid + side, mid - side),
    }
}

fn compute_correlation(ll: f64, rr: f64, lr: f64) -> f64 {
    let denom = sqrt_f64(max_f64(ll * rr, 0.0));
    if denom <= 1.0e-18 {
        return 1.0;
    }
    clamp_f64(lr / denom, -1.0, 1.0)
}

fn one_pole_hp_response(f: &OnePoleHighPass, cos_w: f64, sin_w: f64) -> (f64, f64) {
    let num_re = f.b0 + f.b1 * cos_w;
    let num_im = -f.b1 * sin_w;
    let den_re = 1.0 + f.a1 * cos_w;
    let den_im = -f.a1 * sin_w;
    complex_div(num_re, num_im, den_re, den_im)
}

fn biquad_hp_response(f: &BiquadHighPass, cos_w: f64, sin_w: f64) -> (f64, f64) {
    let cos_2w = cos_w * cos_w - sin_w * sin_w;
    let sin_2w = 2.0 * sin_w * cos_w;
    let num_re = f.b0 + f.b1 * cos_w + f.b2 * cos_2w;
    let num_im = -f.b1 * sin_w - f.b2 * sin_2w;
    let den_re = 1.0 + f.a1 * cos_w + f.a2 * cos_2w;
    let den_im = -f.a1 * sin_w - f.a2 * sin_2w;
    complex_div(num_re, num_im, den_re, den_im)
}

fn complex_mul(ar: f64, ai: f64, br: f64, bi: f64) -> (f64, f64) {
    (ar * br - ai * bi, ar * bi + ai * br)
}

fn complex_div(ar: f64, ai: f64, br: f64, bi: f64) -> (f64, f64) {
    let denom = br * br + bi * bi;
    if denom <= 1.0e-30 {
        return (0.0, 0.0);
    }
    ((ar * br + ai * bi) / denom, (ai * br - ar * bi) / denom)
}

fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    flush_denormal(x)
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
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

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

fn sin_cos_kernel(r: f64) -> (f64, f64) {
    let r2 = r * r;
    let s = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0 + r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))));
    let c = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0
                    + r2 * (1.0 / 40_320.0 + r2 * (-1.0 / 3_628_800.0 + r2 / 479_001_600.0)))));
    (s, c)
}

fn reduce_angle(x: f64) -> (i64, f64) {
    let q = floor_f64((x + QUARTER_PI) / HALF_PI);
    let k = q as i64;
    let r = x - (k as f64) * HALF_PI;
    (k, r)
}

fn floor_f64(x: f64) -> f64 {
    let trunc = x as i64;
    let f = trunc as f64;
    if x < f { f - 1.0 } else { f }
}

fn sin_f64(x: f64) -> f64 {
    let (k, r) = reduce_angle(x);
    let (s, c) = sin_cos_kernel(r);
    match k.rem_euclid(4) {
        0 => s,
        1 => c,
        2 => -s,
        _ => -c,
    }
}

fn cos_f64(x: f64) -> f64 {
    let (k, r) = reduce_angle(x);
    let (s, c) = sin_cos_kernel(r);
    match k.rem_euclid(4) {
        0 => c,
        1 => -s,
        2 => -c,
        _ => s,
    }
}

fn tan_f64(x: f64) -> f64 {
    let c = cos_f64(x);
    if abs_f64(c) < 1.0e-15 {
        return if sin_f64(x) >= 0.0 { 1.0e15 } else { -1.0e15 };
    }
    sin_f64(x) / c
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x < -708.0 {
        return 0.0;
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    let kf = floor_f64(x / LN_2 + 0.5);
    let k = kf as i64;
    let r = x - kf * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1.0;
    while n <= 16.0 {
        term *= r / n;
        sum += term;
        n += 1.0;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mut mant = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if mant > SQRT_2 {
        mant *= 0.5;
        exp += 1;
    }
    let u = (mant - 1.0) / (mant + 1.0);
    let u2 = u * u;
    let series = 1.0
        + u2 * (1.0 / 3.0
            + u2 * (1.0 / 5.0
                + u2 * (1.0 / 7.0 + u2 * (1.0 / 9.0 + u2 * (1.0 / 11.0 + u2 * (1.0 / 13.0))))));
    2.0 * u * series + (exp as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * LN_10 * 0.05)
}

fn linear_to_db(linear: f64) -> f64 {
    let clamped = max_f64(abs_f64(linear), METER_FLOOR_LINEAR);
    20.0 * log10_f64(clamped)
}

#[cfg(test)]
mod tests;
