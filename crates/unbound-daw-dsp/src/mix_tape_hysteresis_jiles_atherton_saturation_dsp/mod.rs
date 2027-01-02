#![cfg_attr(not(test), no_std)]

use core::fmt;

const LN_2: f64 = 0.693_147_180_559_945_3;
const LN_10: f64 = 2.302_585_092_994_046;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;
const TWO_PI: f64 = 6.283_185_307_179_586;
#[cfg(test)]
const PI: f64 = 3.141_592_653_589_793;
const EPS_DENOM: f64 = 1.0e-9;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TapeHysteresisError {
    InvalidSampleRate,
    InvalidDrive,
    InvalidBias,
    InvalidSaturation,
    InvalidCoercivity,
    InvalidReversibility,
    InvalidMeanFieldAlpha,
    InvalidTapeSpeed,
    InvalidSelfErasure,
    InvalidPreEmphasis,
    InvalidOutputTrim,
    InvalidMix,
    InvalidDcBlockHz,
    InvalidOversampling,
    BufferMismatch,
    NonFiniteSample,
}

impl fmt::Display for TapeHysteresisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                f.write_str("采样率必须为有限正数且在 8000 Hz 至 384000 Hz 之间")
            }
            Self::InvalidDrive => f.write_str("驱动增益必须为有限值且在 -24 dB 至 36 dB 之间"),
            Self::InvalidBias => f.write_str("偏磁强度必须为有限值且在 0.0 至 1.0 之间"),
            Self::InvalidSaturation => f.write_str("饱和强度必须为有限值且在 0.0 至 1.0 之间"),
            Self::InvalidCoercivity => f.write_str("矫顽力参数必须为有限值且在 0.01 至 2.0 之间"),
            Self::InvalidReversibility => {
                f.write_str("磁畴壁可逆系数必须为有限值且在 0.0 至 0.95 之间")
            }
            Self::InvalidMeanFieldAlpha => {
                f.write_str("平均场耦合系数必须为有限值且在 0.0 至 0.1 之间")
            }
            Self::InvalidTapeSpeed => {
                f.write_str("磁带速度必须为有限正数且在 1.875 ips 至 60.0 ips 之间")
            }
            Self::InvalidSelfErasure => {
                f.write_str("高频自擦除强度必须为有限值且在 0.0 至 1.0 之间")
            }
            Self::InvalidPreEmphasis => {
                f.write_str("高频预加重必须为有限值且在 0.0 dB 至 12.0 dB 之间")
            }
            Self::InvalidOutputTrim => {
                f.write_str("输出微调增益必须为有限值且在 -24.0 dB 至 24.0 dB 之间")
            }
            Self::InvalidMix => f.write_str("干湿比必须为有限值且在 0.0 至 1.0 之间"),
            Self::InvalidDcBlockHz => {
                f.write_str("直流阻断截止频率必须为有限值且在 5.0 Hz 至 80.0 Hz 之间")
            }
            Self::InvalidOversampling => f.write_str("过采样倍率必须为 1、2、4 或 8"),
            Self::BufferMismatch => f.write_str("输入与输出缓冲区长度不一致"),
            Self::NonFiniteSample => f.write_str("检测到非有限浮点采样值"),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TapeFormulaPreset {
    Master456,
    Vintage250,
    HighBiasChrome,
    MetalIv,
}

impl TapeFormulaPreset {
    pub fn into_params(self, sample_rate_hz: f64) -> TapeHysteresisParams {
        match self {
            Self::Master456 => TapeHysteresisParams {
                sample_rate_hz,
                drive_db: 3.0,
                saturation: 0.55,
                bias: 0.62,
                coercivity: 0.42,
                reversibility: 0.32,
                mean_field_alpha: 0.018,
                tape_speed_ips: 15.0,
                self_erasure_amount: 0.38,
                hf_pre_emphasis_db: 3.5,
                output_trim_db: -1.5,
                mix: 1.0,
                dc_block_hz: 18.0,
                oversampling: 4,
            },
            Self::Vintage250 => TapeHysteresisParams {
                sample_rate_hz,
                drive_db: 5.5,
                saturation: 0.72,
                bias: 0.48,
                coercivity: 0.58,
                reversibility: 0.24,
                mean_field_alpha: 0.028,
                tape_speed_ips: 7.5,
                self_erasure_amount: 0.62,
                hf_pre_emphasis_db: 2.5,
                output_trim_db: -3.0,
                mix: 1.0,
                dc_block_hz: 22.0,
                oversampling: 4,
            },
            Self::HighBiasChrome => TapeHysteresisParams {
                sample_rate_hz,
                drive_db: 2.0,
                saturation: 0.48,
                bias: 0.78,
                coercivity: 0.36,
                reversibility: 0.45,
                mean_field_alpha: 0.012,
                tape_speed_ips: 15.0,
                self_erasure_amount: 0.26,
                hf_pre_emphasis_db: 4.5,
                output_trim_db: -1.0,
                mix: 1.0,
                dc_block_hz: 15.0,
                oversampling: 4,
            },
            Self::MetalIv => TapeHysteresisParams {
                sample_rate_hz,
                drive_db: 1.0,
                saturation: 0.38,
                bias: 0.82,
                coercivity: 0.28,
                reversibility: 0.52,
                mean_field_alpha: 0.008,
                tape_speed_ips: 30.0,
                self_erasure_amount: 0.16,
                hf_pre_emphasis_db: 5.0,
                output_trim_db: -0.5,
                mix: 1.0,
                dc_block_hz: 12.0,
                oversampling: 4,
            },
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TapeHysteresisParams {
    pub sample_rate_hz: f64,
    pub drive_db: f64,
    pub saturation: f64,
    pub bias: f64,
    pub coercivity: f64,
    pub reversibility: f64,
    pub mean_field_alpha: f64,
    pub tape_speed_ips: f64,
    pub self_erasure_amount: f64,
    pub hf_pre_emphasis_db: f64,
    pub output_trim_db: f64,
    pub mix: f64,
    pub dc_block_hz: f64,
    pub oversampling: usize,
}

impl Default for TapeHysteresisParams {
    fn default() -> Self {
        TapeFormulaPreset::Master456.into_params(48_000.0)
    }
}

impl TapeHysteresisParams {
    pub fn validate(&self) -> Result<(), TapeHysteresisError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TapeHysteresisError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite() || self.drive_db < -24.0 || self.drive_db > 36.0 {
            return Err(TapeHysteresisError::InvalidDrive);
        }
        if !self.saturation.is_finite() || self.saturation < 0.0 || self.saturation > 1.0 {
            return Err(TapeHysteresisError::InvalidSaturation);
        }
        if !self.bias.is_finite() || self.bias < 0.0 || self.bias > 1.0 {
            return Err(TapeHysteresisError::InvalidBias);
        }
        if !self.coercivity.is_finite() || self.coercivity < 0.01 || self.coercivity > 2.0 {
            return Err(TapeHysteresisError::InvalidCoercivity);
        }
        if !self.reversibility.is_finite() || self.reversibility < 0.0 || self.reversibility > 0.95
        {
            return Err(TapeHysteresisError::InvalidReversibility);
        }
        if !self.mean_field_alpha.is_finite()
            || self.mean_field_alpha < 0.0
            || self.mean_field_alpha > 0.1
        {
            return Err(TapeHysteresisError::InvalidMeanFieldAlpha);
        }
        if !self.tape_speed_ips.is_finite()
            || self.tape_speed_ips < 1.875
            || self.tape_speed_ips > 60.0
        {
            return Err(TapeHysteresisError::InvalidTapeSpeed);
        }
        if !self.self_erasure_amount.is_finite()
            || self.self_erasure_amount < 0.0
            || self.self_erasure_amount > 1.0
        {
            return Err(TapeHysteresisError::InvalidSelfErasure);
        }
        if !self.hf_pre_emphasis_db.is_finite()
            || self.hf_pre_emphasis_db < 0.0
            || self.hf_pre_emphasis_db > 12.0
        {
            return Err(TapeHysteresisError::InvalidPreEmphasis);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < -24.0
            || self.output_trim_db > 24.0
        {
            return Err(TapeHysteresisError::InvalidOutputTrim);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TapeHysteresisError::InvalidMix);
        }
        if !self.dc_block_hz.is_finite() || self.dc_block_hz < 5.0 || self.dc_block_hz > 80.0 {
            return Err(TapeHysteresisError::InvalidDcBlockHz);
        }
        match self.oversampling {
            1 | 2 | 4 | 8 => Ok(()),
            _ => Err(TapeHysteresisError::InvalidOversampling),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct TapeHysteresisMetrics {
    pub peak_in: f64,
    pub peak_out: f64,
    pub max_magnetization: f64,
    pub max_field_h: f64,
    pub estimated_erasure_atten: f64,
    pub hysteresis_loop_energy: f64,
    pub samples_processed: u64,
}

#[derive(Copy, Clone, Debug, PartialEq)]
struct HysteresisCoeffs {
    drive_gain: f64,
    output_gain: f64,
    m_s: f64,
    a_shape: f64,
    k_pin: f64,
    c_rev: f64,
    alpha: f64,
    bias_blend: f64,
    os_rate_hz: f64,
    os_inv: f64,
    pre_emph_gain: f64,
    pre_emph_coeff: f64,
    de_emph_coeff: f64,
    base_erasure_hz: f64,
    erasure_env_attack: f64,
    erasure_env_release: f64,
    dc_r: f64,
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
struct ChannelState {
    m_prev: f64,
    h_prev: f64,
    d_m_prev: f64,
    pre_emph_z1: f64,
    de_emph_z1: f64,
    erasure_lp_z1: f64,
    erasure_env: f64,
    prev_driven: f64,
    dc_x1: f64,
    dc_y1: f64,
    os_prev_in: f64,
}

impl ChannelState {
    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TapeHysteresisProcessor {
    params: TapeHysteresisParams,
    coeffs: HysteresisCoeffs,
    state: ChannelState,
    metrics: TapeHysteresisMetrics,
}

impl TapeHysteresisProcessor {
    pub fn new(params: TapeHysteresisParams) -> Result<Self, TapeHysteresisError> {
        params.validate()?;
        let coeffs = compute_coeffs(&params);
        Ok(Self {
            params,
            coeffs,
            state: ChannelState::default(),
            metrics: TapeHysteresisMetrics::default(),
        })
    }

    pub fn set_params(&mut self, params: TapeHysteresisParams) -> Result<(), TapeHysteresisError> {
        params.validate()?;
        self.coeffs = compute_coeffs(&params);
        self.params = params;
        Ok(())
    }

    pub fn params(&self) -> TapeHysteresisParams {
        self.params
    }

    pub fn reset(&mut self) {
        self.state.reset();
        self.metrics = TapeHysteresisMetrics::default();
    }

    pub fn metrics(&self) -> TapeHysteresisMetrics {
        self.metrics
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let safe_in = if input.is_finite() { input } else { 0.0 };
        self.process_sample_inner(safe_in)
    }

    pub fn process_sample_checked(&mut self, input: f64) -> Result<f64, TapeHysteresisError> {
        if !input.is_finite() {
            return Err(TapeHysteresisError::NonFiniteSample);
        }
        Ok(self.process_sample_inner(input))
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<TapeHysteresisMetrics, TapeHysteresisError> {
        if input.len() != output.len() {
            return Err(TapeHysteresisError::BufferMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample_checked(*src)?;
        }
        Ok(self.metrics)
    }

    pub fn process_in_place(
        &mut self,
        buffer: &mut [f64],
    ) -> Result<TapeHysteresisMetrics, TapeHysteresisError> {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_checked(*sample)?;
        }
        Ok(self.metrics)
    }

    fn process_sample_inner(&mut self, input: f64) -> f64 {
        let abs_in = abs_f64(input);
        if abs_in > self.metrics.peak_in {
            self.metrics.peak_in = abs_in;
        }

        let driven = input * self.coeffs.drive_gain;
        let pre = apply_pre_emphasis(
            driven,
            &mut self.state.pre_emph_z1,
            self.coeffs.pre_emph_coeff,
            self.coeffs.pre_emph_gain,
        );

        let slew = abs_f64(driven - self.state.prev_driven) * self.params.sample_rate_hz / TWO_PI;
        self.state.prev_driven = driven;
        let env_coeff = if slew > self.state.erasure_env {
            self.coeffs.erasure_env_attack
        } else {
            self.coeffs.erasure_env_release
        };
        self.state.erasure_env += env_coeff * (slew - self.state.erasure_env);

        let normalized_slew = clamp_f64(self.state.erasure_env / 8_000.0, 0.0, 4.0);
        let speed_factor = 15.0 / self.params.tape_speed_ips;
        let erasure_depth = clamp_f64(
            self.params.self_erasure_amount * 0.65 * normalized_slew * speed_factor,
            0.0,
            0.88,
        );
        self.metrics.estimated_erasure_atten = erasure_depth;

        let os = self.params.oversampling;
        let prev_in = self.state.os_prev_in;
        self.state.os_prev_in = pre;

        let mut mag_out = 0.0;
        for step in 1..=os {
            let frac = (step as f64) * self.coeffs.os_inv;
            let h_target = prev_in + (pre - prev_in) * frac;
            let delta_h = h_target - self.state.h_prev;
            let abs_h = abs_f64(h_target);
            if abs_h > self.metrics.max_field_h {
                self.metrics.max_field_h = abs_h;
            }

            let m_ja = step_jiles_atherton_rk2(
                h_target,
                self.state.h_prev,
                self.state.m_prev,
                &self.coeffs,
            );
            let h_eff = h_target + self.coeffs.alpha * self.state.m_prev;
            let m_an = self.coeffs.m_s * langevin_f64(h_eff / self.coeffs.a_shape);
            let m_biased = m_ja + self.coeffs.bias_blend * (m_an - m_ja);
            let m_clamped = clamp_f64(m_biased, -self.coeffs.m_s * 1.35, self.coeffs.m_s * 1.35);

            let abs_m = abs_f64(m_clamped);
            if abs_m > self.metrics.max_magnetization {
                self.metrics.max_magnetization = abs_m;
            }
            self.metrics.hysteresis_loop_energy +=
                abs_f64(delta_h * (m_clamped - self.state.m_prev));

            self.state.d_m_prev = if abs_f64(delta_h) > EPS_DENOM {
                (m_clamped - self.state.m_prev) / delta_h
            } else {
                0.0
            };
            self.state.m_prev = m_clamped;
            self.state.h_prev = h_target;
            mag_out = m_clamped;
        }

        let norm_mag = mag_out / self.coeffs.m_s;
        let dyn_cutoff = clamp_f64(
            self.coeffs.base_erasure_hz * (1.0 - erasure_depth),
            1_200.0,
            self.params.sample_rate_hz * 0.45,
        );
        let lp_alpha = 1.0 - exp_f64(-TWO_PI * dyn_cutoff / self.params.sample_rate_hz);
        self.state.erasure_lp_z1 += lp_alpha * (norm_mag - self.state.erasure_lp_z1);

        let de_emph = apply_de_emphasis(
            self.state.erasure_lp_z1,
            &mut self.state.de_emph_z1,
            self.coeffs.de_emph_coeff,
            self.coeffs.pre_emph_gain,
        );

        let dc_blocked = de_emph - self.state.dc_x1 + self.coeffs.dc_r * self.state.dc_y1;
        self.state.dc_x1 = de_emph;
        self.state.dc_y1 = if dc_blocked.is_finite() {
            dc_blocked
        } else {
            0.0
        };

        let wet = self.state.dc_y1 * self.coeffs.output_gain;
        let out = input + self.params.mix * (wet - input);
        let safe_out = if out.is_finite() { out } else { 0.0 };

        let abs_out = abs_f64(safe_out);
        if abs_out > self.metrics.peak_out {
            self.metrics.peak_out = abs_out;
        }
        self.metrics.samples_processed = self.metrics.samples_processed.saturating_add(1);
        safe_out
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TapeHysteresisStereoProcessor {
    left: TapeHysteresisProcessor,
    right: TapeHysteresisProcessor,
}

impl TapeHysteresisStereoProcessor {
    pub fn new(params: TapeHysteresisParams) -> Result<Self, TapeHysteresisError> {
        Ok(Self {
            left: TapeHysteresisProcessor::new(params)?,
            right: TapeHysteresisProcessor::new(params)?,
        })
    }

    pub fn set_params(&mut self, params: TapeHysteresisParams) -> Result<(), TapeHysteresisError> {
        self.left.set_params(params)?;
        self.right.set_params(params)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn left_metrics(&self) -> TapeHysteresisMetrics {
        self.left.metrics()
    }

    pub fn right_metrics(&self) -> TapeHysteresisMetrics {
        self.right.metrics()
    }

    pub fn process_frame(
        &mut self,
        left: f64,
        right: f64,
    ) -> Result<(f64, f64), TapeHysteresisError> {
        let out_l = self.left.process_sample_checked(left)?;
        let out_r = self.right.process_sample_checked(right)?;
        Ok((out_l, out_r))
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(), TapeHysteresisError> {
        if left_in.len() != right_in.len()
            || left_in.len() != left_out.len()
            || left_in.len() != right_out.len()
        {
            return Err(TapeHysteresisError::BufferMismatch);
        }
        self.left.process_block(left_in, left_out)?;
        self.right.process_block(right_in, right_out)?;
        Ok(())
    }
}

fn compute_coeffs(params: &TapeHysteresisParams) -> HysteresisCoeffs {
    let drive_gain = db_to_lin_f64(params.drive_db);
    let output_gain = db_to_lin_f64(params.output_trim_db);

    let m_s = 1.65 - 0.85 * params.saturation;
    let a_shape = clamp_f64(
        0.55 - 0.30 * params.saturation + 0.18 * params.bias,
        0.12,
        0.90,
    );
    let k_pin = clamp_f64(params.coercivity * (1.0 - 0.55 * params.bias), 0.008, 2.0);
    let c_rev = clamp_f64(params.reversibility, 0.0, 0.95);
    let alpha = clamp_f64(params.mean_field_alpha, 0.0, 0.1);
    let bias_blend = clamp_f64(params.bias * 0.48, 0.0, 0.48);

    let os_rate_hz = params.sample_rate_hz * (params.oversampling as f64);
    let os_inv = 1.0 / (params.oversampling as f64);

    let pre_emph_gain = db_to_lin_f64(params.hf_pre_emphasis_db);
    let emph_hz = 2_800.0;
    let pre_emph_coeff = exp_f64(-TWO_PI * emph_hz / params.sample_rate_hz);
    let de_emph_coeff = pre_emph_coeff;

    let base_erasure_hz = clamp_f64(
        4_500.0 + params.tape_speed_ips * 1_100.0,
        5_000.0,
        params.sample_rate_hz * 0.45,
    );
    let erasure_env_attack = 1.0 - exp_f64(-1.0 / (params.sample_rate_hz * 0.002));
    let erasure_env_release = 1.0 - exp_f64(-1.0 / (params.sample_rate_hz * 0.035));

    let dc_r = clamp_f64(
        1.0 - (TWO_PI * params.dc_block_hz / params.sample_rate_hz),
        0.90,
        0.9999,
    );

    HysteresisCoeffs {
        drive_gain,
        output_gain,
        m_s,
        a_shape,
        k_pin,
        c_rev,
        alpha,
        bias_blend,
        os_rate_hz,
        os_inv,
        pre_emph_gain,
        pre_emph_coeff,
        de_emph_coeff,
        base_erasure_hz,
        erasure_env_attack,
        erasure_env_release,
        dc_r,
    }
}

fn jiles_atherton_slope(h: f64, m: f64, delta: f64, coeffs: &HysteresisCoeffs) -> f64 {
    let h_eff = h + coeffs.alpha * m;
    let x = h_eff / coeffs.a_shape;
    let m_an = coeffs.m_s * langevin_f64(x);
    let d_m_an_dh_eff = (coeffs.m_s / coeffs.a_shape) * langevin_deriv_f64(x);

    let diff = m_an - m;
    let irr_term = if delta * diff > 0.0 {
        let denom_raw = delta * coeffs.k_pin - coeffs.alpha * diff;
        let denom = if abs_f64(denom_raw) < EPS_DENOM {
            if denom_raw >= 0.0 {
                EPS_DENOM
            } else {
                -EPS_DENOM
            }
        } else {
            denom_raw
        };
        (1.0 - coeffs.c_rev) * (diff / denom)
    } else {
        0.0
    };

    let rev_term = coeffs.c_rev * d_m_an_dh_eff;
    let total_denom_raw = 1.0 - coeffs.c_rev * coeffs.alpha * d_m_an_dh_eff;
    let total_denom = if abs_f64(total_denom_raw) < EPS_DENOM {
        EPS_DENOM
    } else {
        total_denom_raw
    };

    let slope = (irr_term + rev_term) / total_denom;
    if slope.is_finite() {
        clamp_f64(slope, 0.0, 24.0)
    } else {
        0.0
    }
}

fn step_jiles_atherton_rk2(
    h_next: f64,
    h_prev: f64,
    m_prev: f64,
    coeffs: &HysteresisCoeffs,
) -> f64 {
    let delta_h = h_next - h_prev;
    if abs_f64(delta_h) < EPS_DENOM {
        return m_prev;
    }
    let delta = if delta_h >= 0.0 { 1.0 } else { -1.0 };
    let k1 = jiles_atherton_slope(h_prev, m_prev, delta, coeffs);
    let h_mid = h_prev + 0.5 * delta_h;
    let m_mid = m_prev + 0.5 * delta_h * k1;
    let k2 = jiles_atherton_slope(h_mid, m_mid, delta, coeffs);
    let m_next = m_prev + delta_h * k2;
    if m_next.is_finite() {
        let _ = coeffs.os_rate_hz;
        m_next
    } else {
        m_prev
    }
}

fn apply_pre_emphasis(x: f64, z1: &mut f64, coeff: f64, gain: f64) -> f64 {
    let lp = (1.0 - coeff) * x + coeff * *z1;
    *z1 = lp;
    let hp = x - lp;
    x + (gain - 1.0) * hp
}

fn apply_de_emphasis(x: f64, z1: &mut f64, coeff: f64, gain: f64) -> f64 {
    let lp = (1.0 - coeff) * x + coeff * *z1;
    *z1 = lp;
    let inv_gain = 1.0 / gain;
    lp + inv_gain * (x - lp)
}

fn langevin_f64(x: f64) -> f64 {
    let ax = abs_f64(x);
    if ax < 1.0e-3 {
        let x2 = x * x;
        return x * (1.0 / 3.0 - x2 / 45.0 + (2.0 * x2 * x2) / 945.0);
    }
    if ax > 20.0 {
        let s = if x >= 0.0 { 1.0 } else { -1.0 };
        return s - 1.0 / x;
    }
    let e_pos = exp_f64(x);
    let e_neg = exp_f64(-x);
    let coth = (e_pos + e_neg) / (e_pos - e_neg);
    coth - 1.0 / x
}

fn langevin_deriv_f64(x: f64) -> f64 {
    let ax = abs_f64(x);
    if ax < 1.0e-3 {
        let x2 = x * x;
        return 1.0 / 3.0 - x2 / 15.0 + (2.0 * x2 * x2) / 189.0;
    }
    if ax > 20.0 {
        return 1.0 / (x * x);
    }
    let e_pos = exp_f64(x);
    let e_neg = exp_f64(-x);
    let sh = 0.5 * (e_pos - e_neg);
    let inv_x2 = 1.0 / (x * x);
    let inv_sh2 = 1.0 / (sh * sh);
    let d = inv_x2 - inv_sh2;
    if d < 0.0 { 0.0 } else { d }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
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

fn db_to_lin_f64(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

fn exp_f64(x: f64) -> f64 {
    let cx = clamp_f64(x, -80.0, 80.0);
    let n_f = floor_f64(cx * INV_LN_2 + 0.5);
    let n = n_f as i64;
    let r = cx - n_f * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut idx = 1;
    while idx <= 12 {
        term *= r / (idx as f64);
        sum += term;
        idx += 1;
    }

    let pow2 = f64::from_bits(((n + 1023) as u64) << 52);
    sum * pow2
}

fn floor_f64(x: f64) -> f64 {
    let t = x as i64;
    let tf = t as f64;
    if tf > x { tf - 1.0 } else { tf }
}

#[cfg(test)]
fn sin_approx_f64(x: f64) -> f64 {
    let cycles = floor_f64((x + PI) / TWO_PI);
    let r = x - cycles * TWO_PI;
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut k = 1;
    while k <= 9 {
        let denom = ((2 * k) * (2 * k + 1)) as f64;
        term *= -r2 / denom;
        sum += term;
        k += 1;
    }
    sum
}

#[cfg(test)]
mod tests;
