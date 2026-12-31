use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_SATURATION: f64 = 0.1;
const MAX_SATURATION: f64 = 10.0;
const MIN_DOMAIN_WIDTH: f64 = 0.05;
const MAX_DOMAIN_WIDTH: f64 = 5.0;
const MIN_PINNING: f64 = 0.01;
const MAX_PINNING: f64 = 2.0;
const MIN_REVERSIBILITY: f64 = 0.0;
const MAX_REVERSIBILITY: f64 = 0.99;
const MIN_ALPHA: f64 = 0.0;
const MAX_ALPHA: f64 = 0.5;
const MIN_DC_BIAS: f64 = -0.5;
const MAX_DC_BIAS: f64 = 0.5;
const DENORMAL_FLOOR: f64 = 1.0e-18;
const DENOM_EPSILON: f64 = 1.0e-9;
const LN_2: f64 = 0.693_147_180_559_945_3;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;
const LN_10_OVER_20: f64 = 0.115_129_254_649_702_29;
const TWO_PI: f64 = 6.283_185_307_179_586;
const DC_BLOCK_HZ: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeHysteresisError {
    InvalidSampleRate,
    InvalidDrive,
    InvalidSaturation,
    InvalidDomainWidth,
    InvalidPinning,
    InvalidReversibility,
    InvalidAlpha,
    InvalidBias,
    InvalidMix,
    InvalidOutputGain,
    InvalidStereoLink,
    InvalidOversampling,
    NonFiniteInput,
    MismatchedChannelLength,
}

impl fmt::Display for TapeHysteresisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidDrive => "输入驱动增益必须为有限值且位于 -24 dB 至 +24 dB 之间",
            Self::InvalidSaturation => "磁化饱和强度必须为有限正数且位于 0.1 至 10.0 之间",
            Self::InvalidDomainWidth => "磁畴形状参数必须为有限正数且位于 0.05 至 5.0 之间",
            Self::InvalidPinning => "磁畴钉扎系数必须为有限正数且位于 0.01 至 2.0 之间",
            Self::InvalidReversibility => "可逆磁化系数必须为有限值且位于 0.0 至 0.99 之间",
            Self::InvalidAlpha => "磁畴耦合系数必须为有限值且位于 0.0 至 0.5 之间",
            Self::InvalidBias => "直流偏磁量必须为有限值且位于 -0.5 至 0.5 之间",
            Self::InvalidMix => "干湿比必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputGain => "输出补偿增益必须为有限值且位于 -24 dB 至 +24 dB 之间",
            Self::InvalidStereoLink => "立体声耦合度必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOversampling => "过采样倍数仅支持 1、2、4 或 8 倍",
            Self::NonFiniteInput => "输入音频样本包含非有限数值（NaN 或无穷大）",
            Self::MismatchedChannelLength => "左右声道缓冲长度不一致",
        };
        f.write_str(message)
    }
}

impl Error for TapeHysteresisError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeHysteresisConfig {
    pub sample_rate_hz: f64,
    pub drive_db: f64,
    pub saturation_m_s: f64,
    pub domain_width_a: f64,
    pub pinning_k: f64,
    pub reversibility_c: f64,
    pub coupling_alpha: f64,
    pub dc_bias: f64,
    pub mix: f64,
    pub output_gain_db: f64,
    pub stereo_link: f64,
    pub oversampling: u8,
}

impl Default for TapeHysteresisConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            drive_db: 0.0,
            saturation_m_s: 1.0,
            domain_width_a: 0.5,
            pinning_k: 0.25,
            reversibility_c: 0.15,
            coupling_alpha: 0.015,
            dc_bias: 0.0,
            mix: 1.0,
            output_gain_db: 0.0,
            stereo_link: 0.2,
            oversampling: 2,
        }
    }
}

impl TapeHysteresisConfig {
    pub fn validate(&self) -> Result<(), TapeHysteresisError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TapeHysteresisError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite() || self.drive_db < MIN_GAIN_DB || self.drive_db > MAX_GAIN_DB
        {
            return Err(TapeHysteresisError::InvalidDrive);
        }
        if !self.saturation_m_s.is_finite()
            || self.saturation_m_s < MIN_SATURATION
            || self.saturation_m_s > MAX_SATURATION
        {
            return Err(TapeHysteresisError::InvalidSaturation);
        }
        if !self.domain_width_a.is_finite()
            || self.domain_width_a < MIN_DOMAIN_WIDTH
            || self.domain_width_a > MAX_DOMAIN_WIDTH
        {
            return Err(TapeHysteresisError::InvalidDomainWidth);
        }
        if !self.pinning_k.is_finite()
            || self.pinning_k < MIN_PINNING
            || self.pinning_k > MAX_PINNING
        {
            return Err(TapeHysteresisError::InvalidPinning);
        }
        if !self.reversibility_c.is_finite()
            || self.reversibility_c < MIN_REVERSIBILITY
            || self.reversibility_c > MAX_REVERSIBILITY
        {
            return Err(TapeHysteresisError::InvalidReversibility);
        }
        if !self.coupling_alpha.is_finite()
            || self.coupling_alpha < MIN_ALPHA
            || self.coupling_alpha > MAX_ALPHA
        {
            return Err(TapeHysteresisError::InvalidAlpha);
        }
        if !self.dc_bias.is_finite() || self.dc_bias < MIN_DC_BIAS || self.dc_bias > MAX_DC_BIAS {
            return Err(TapeHysteresisError::InvalidBias);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TapeHysteresisError::InvalidMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_GAIN_DB
            || self.output_gain_db > MAX_GAIN_DB
        {
            return Err(TapeHysteresisError::InvalidOutputGain);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(TapeHysteresisError::InvalidStereoLink);
        }
        if !matches!(self.oversampling, 1 | 2 | 4 | 8) {
            return Err(TapeHysteresisError::InvalidOversampling);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeHysteresisTelemetry {
    pub left_magnetization: f64,
    pub right_magnetization: f64,
    pub mean_abs_magnetization: f64,
    pub stereo_flux_delta: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct JilesChannelState {
    h_prev: f64,
    m_state: f64,
    dc_prev_x: f64,
    dc_prev_y: f64,
}

impl JilesChannelState {
    const fn zero() -> Self {
        Self {
            h_prev: 0.0,
            m_state: 0.0,
            dc_prev_x: 0.0,
            dc_prev_y: 0.0,
        }
    }

    fn reset(&mut self) {
        *self = Self::zero();
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeHysteresisProcessor {
    config: TapeHysteresisConfig,
    left: JilesChannelState,
    right: JilesChannelState,
    drive_linear: f64,
    output_linear: f64,
    dc_block_coeff: f64,
}

impl TapeHysteresisProcessor {
    pub fn new(config: TapeHysteresisConfig) -> Result<Self, TapeHysteresisError> {
        config.validate()?;
        let drive_linear = db_to_linear(config.drive_db);
        let output_linear = db_to_linear(config.output_gain_db);
        let dc_block_coeff = compute_dc_block_coeff(config.sample_rate_hz);
        Ok(Self {
            config,
            left: JilesChannelState::zero(),
            right: JilesChannelState::zero(),
            drive_linear,
            output_linear,
            dc_block_coeff,
        })
    }

    pub fn config(&self) -> &TapeHysteresisConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: TapeHysteresisConfig) -> Result<(), TapeHysteresisError> {
        config.validate()?;
        self.drive_linear = db_to_linear(config.drive_db);
        self.output_linear = db_to_linear(config.output_gain_db);
        self.dc_block_coeff = compute_dc_block_coeff(config.sample_rate_hz);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn magnetization_pair(&self) -> (f64, f64) {
        (self.left.m_state, self.right.m_state)
    }

    pub fn telemetry(&self) -> TapeHysteresisTelemetry {
        let abs_l = self.left.m_state.abs();
        let abs_r = self.right.m_state.abs();
        TapeHysteresisTelemetry {
            left_magnetization: self.left.m_state,
            right_magnetization: self.right.m_state,
            mean_abs_magnetization: 0.5 * (abs_l + abs_r),
            stereo_flux_delta: (self.left.m_state - self.right.m_state).abs(),
        }
    }

    pub fn process_sample_pair(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), TapeHysteresisError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(TapeHysteresisError::NonFiniteInput);
        }
        let dry_l = left as f64;
        let dry_r = right as f64;
        let link = self.config.stereo_link;
        let common_flux = 0.5 * (dry_l + dry_r);
        let in_l =
            (dry_l * (1.0 - link) + common_flux * link) * self.drive_linear + self.config.dc_bias;
        let in_r =
            (dry_r * (1.0 - link) + common_flux * link) * self.drive_linear + self.config.dc_bias;

        let wet_l = advance_channel(&mut self.left, in_l, &self.config, self.dc_block_coeff);
        let wet_r = advance_channel(&mut self.right, in_r, &self.config, self.dc_block_coeff);

        let mix = self.config.mix;
        let out_l = (dry_l * (1.0 - mix) + wet_l * mix) * self.output_linear;
        let out_r = (dry_r * (1.0 - mix) + wet_r * mix) * self.output_linear;

        Ok((flush_denormal(out_l) as f32, flush_denormal(out_r) as f32))
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TapeHysteresisError> {
        if left.len() != right.len() {
            return Err(TapeHysteresisError::MismatchedChannelLength);
        }
        for (l_sample, r_sample) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample_pair(*l_sample, *r_sample)?;
            *l_sample = out_l;
            *r_sample = out_r;
        }
        Ok(())
    }
}

fn advance_channel(
    state: &mut JilesChannelState,
    h_target: f64,
    cfg: &TapeHysteresisConfig,
    dc_coeff: f64,
) -> f64 {
    let steps = usize::from(cfg.oversampling);
    let h_start = state.h_prev;
    let dh = (h_target - h_start) / (steps as f64);
    let mut m = state.m_state;
    let mut h = h_start;

    for _ in 0..steps {
        m = rk4_step(h, m, dh, cfg);
        h += dh;
    }

    m = clamp_and_flush(m, cfg.saturation_m_s);
    state.h_prev = h_target;
    state.m_state = m;

    let normalized = m / cfg.saturation_m_s;
    let dc_out = normalized - state.dc_prev_x + dc_coeff * state.dc_prev_y;
    state.dc_prev_x = normalized;
    state.dc_prev_y = flush_denormal(dc_out);
    state.dc_prev_y
}

fn rk4_step(h: f64, m: f64, dh: f64, cfg: &TapeHysteresisConfig) -> f64 {
    if dh == 0.0 {
        return m;
    }
    let dir = if dh > 0.0 { 1.0 } else { -1.0 };
    let k1 = jiles_slope(h, m, dir, cfg);
    let k2 = jiles_slope(h + 0.5 * dh, m + 0.5 * dh * k1, dir, cfg);
    let k3 = jiles_slope(h + 0.5 * dh, m + 0.5 * dh * k2, dir, cfg);
    let k4 = jiles_slope(h + dh, m + dh * k3, dir, cfg);
    let next_m = m + (dh / 6.0) * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
    clamp_and_flush(next_m, cfg.saturation_m_s)
}

fn jiles_slope(h: f64, m: f64, dir: f64, cfg: &TapeHysteresisConfig) -> f64 {
    let m_s = cfg.saturation_m_s;
    let a = cfg.domain_width_a;
    let k = cfg.pinning_k;
    let c = cfg.reversibility_c;
    let alpha = cfg.coupling_alpha;

    let h_eff = h + alpha * m;
    let q = h_eff / a;
    let m_an = m_s * langevin(q);
    let dm_an_dq = m_s * langevin_deriv(q) / a;
    let diff = m_an - m;
    let delta_m = if diff * dir > 0.0 { 1.0 } else { 0.0 };

    let c_k_d = c * k * dir;
    let num = delta_m * diff + c_k_d * dm_an_dq;
    let denom = k * dir * (1.0 - c) - alpha * diff - c_k_d * alpha * dm_an_dq;
    if denom.abs() < DENOM_EPSILON {
        return 0.0;
    }
    let slope = num / denom;
    if slope.is_finite() {
        slope.clamp(-25.0 * m_s, 25.0 * m_s)
    } else {
        0.0
    }
}

fn langevin(x: f64) -> f64 {
    let abs_x = x.abs();
    if abs_x < 1.0e-3 {
        let x2 = x * x;
        return x * (1.0 / 3.0 - x2 * (1.0 / 45.0 - x2 * (2.0 / 945.0)));
    }
    if abs_x > 18.0 {
        let s = if x > 0.0 { 1.0 } else { -1.0 };
        return s - 1.0 / x;
    }
    let t = tanh_approx(x);
    if t.abs() < DENOM_EPSILON {
        return 0.0;
    }
    (1.0 / t) - (1.0 / x)
}

fn langevin_deriv(x: f64) -> f64 {
    let abs_x = x.abs();
    if abs_x < 1.0e-3 {
        let x2 = x * x;
        return 1.0 / 3.0 - x2 * (1.0 / 15.0 - x2 * (2.0 / 189.0));
    }
    if abs_x > 18.0 {
        return 1.0 / (x * x);
    }
    let t = tanh_approx(x);
    let t2 = t * t;
    if t2 < DENOM_EPSILON {
        return 1.0 / 3.0;
    }
    let csch2 = (1.0 - t2) / t2;
    let val = (1.0 / (x * x)) - csch2;
    if val > 0.0 { val } else { 0.0 }
}

fn tanh_approx(x: f64) -> f64 {
    if x >= 18.0 {
        return 1.0;
    }
    if x <= -18.0 {
        return -1.0;
    }
    if x >= 0.0 {
        let e = exp_approx(-2.0 * x);
        (1.0 - e) / (1.0 + e)
    } else {
        let e = exp_approx(2.0 * x);
        (e - 1.0) / (e + 1.0)
    }
}

fn exp_approx(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::from_bits(0x7FE0_0000_0000_0000);
    }
    let scaled = x * INV_LN_2;
    let n_f = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let n = n_f.clamp(-1022, 1022);
    let r = x - (n as f64) * LN_2;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0 + r * (1.0 / 720.0 + r * (1.0 / 5_040.0)))))));
    let exp_bits = ((n + 1023) as u64) << 52;
    let pow2 = f64::from_bits(exp_bits);
    poly * pow2
}

fn db_to_linear(db: f64) -> f64 {
    exp_approx(db * LN_10_OVER_20)
}

fn compute_dc_block_coeff(sample_rate_hz: f64) -> f64 {
    let w = -TWO_PI * DC_BLOCK_HZ / sample_rate_hz;
    exp_approx(w).clamp(0.9, 0.9999)
}

fn clamp_and_flush(value: f64, limit: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    flush_denormal(value.clamp(-limit, limit))
}

fn flush_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

#[cfg(test)]
mod tests;
