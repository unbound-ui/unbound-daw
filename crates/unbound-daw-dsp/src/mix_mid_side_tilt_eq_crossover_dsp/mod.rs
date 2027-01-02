#![cfg_attr(not(test), no_std)]

const PI: f64 = 3.141_592_653_589_793;
const TWO_PI: f64 = 6.283_185_307_179_586;
const FRAC_PI_2: f64 = 1.570_796_326_794_896_6;
const FRAC_PI_4: f64 = 0.785_398_163_397_448_3;
const SQRT_2: f64 = 1.414_213_562_373_095_1;
const SQRT_HALF: f64 = 0.707_106_781_186_547_6;
const LN2: f64 = 0.693_147_180_559_945_3;
const INV_LN2: f64 = 1.442_695_040_888_963_4;
const LN10: f64 = 2.302_585_092_994_046;
const LN10_OVER_20: f64 = 0.115_129_254_649_702_29;
const EPS_ENERGY: f64 = 1.0e-18;

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if !x.is_finite() {
        lo
    } else if x < lo {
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
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let scaled = x * INV_LN2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = x - (k as f64) * LN2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let mut exp_i = (((bits >> 52) & 0x7ff) as i32) - 1023;
    let mut mant = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if mant > SQRT_2 {
        mant *= 0.5;
        exp_i += 1;
    }
    let t = (mant - 1.0) / (mant + 1.0);
    let t2 = t * t;
    let mut pow_t = t;
    let mut sum = 0.0;
    let mut k = 0;
    while k < 9 {
        let denom = (2 * k + 1) as f64;
        sum += pow_t / denom;
        pow_t *= t2;
        k += 1;
    }
    2.0 * sum + (exp_i as f64) * LN2
}

fn sin_poly(r: f64) -> f64 {
    let r2 = r * r;
    r * (1.0
        + r2 * (-1.0 / 6.0
            + r2 * (1.0 / 120.0
                + r2 * (-1.0 / 5_040.0 + r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))))
}

fn cos_poly(r: f64) -> f64 {
    let r2 = r * r;
    1.0 + r2
        * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0
                    + r2 * (1.0 / 40_320.0 + r2 * (-1.0 / 3_628_800.0 + r2 / 479_001_600.0)))))
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let turns = x / TWO_PI;
    let k = if turns >= 0.0 {
        (turns + 0.5) as i64
    } else {
        (turns - 0.5) as i64
    };
    let mut r = x - (k as f64) * TWO_PI;
    let mut cos_sign = 1.0;
    if r > FRAC_PI_2 {
        r = PI - r;
        cos_sign = -1.0;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
        cos_sign = -1.0;
    }
    let (s, c) = if r > FRAC_PI_4 {
        let u = FRAC_PI_2 - r;
        (cos_poly(u), sin_poly(u))
    } else if r < -FRAC_PI_4 {
        let u = FRAC_PI_2 + r;
        (-cos_poly(u), sin_poly(u))
    } else {
        (sin_poly(r), cos_poly(r))
    };
    (s, c * cos_sign)
}

pub fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * LN10_OVER_20)
}

pub fn linear_to_db(linear: f64) -> f64 {
    let safe = if !linear.is_finite() || linear < 1.0e-12 {
        1.0e-12
    } else {
        linear
    };
    20.0 * ln_f64(safe) / LN10
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiltEqError {
    InvalidSampleRate,
    InvalidPivotFreq,
    InvalidTiltGainDb,
    InvalidShelfSlope,
    InvalidStereoWidth,
    InvalidMatrixGain,
    InvalidSmoothingCoeff,
    InvalidFrameLength,
    NonFiniteSample,
}

impl TiltEqError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为 8000 至 384000 Hz 之间的有限值",
            Self::InvalidPivotFreq => "交叉枢轴频率无效，必须位于 20 Hz 与奈奎斯特频率 0.45 倍之间",
            Self::InvalidTiltGainDb => "倾斜增益无效，必须位于 -12 dB 至 +12 dB 之间",
            Self::InvalidShelfSlope => "分频滤波 Q 值无效，必须位于 0.35 至 2.5 之间",
            Self::InvalidStereoWidth => "立体声宽度系数无效，必须位于 0.0 至 2.0 之间",
            Self::InvalidMatrixGain => "中侧矩阵补偿增益无效，必须位于 0.0 至 2.0 之间",
            Self::InvalidSmoothingCoeff => "参数平滑系数无效，必须位于 0.0 至 0.9999 之间",
            Self::InvalidFrameLength => "左右声道缓冲区长度不一致",
            Self::NonFiniteSample => "检测到非有限音频采样值（NaN 或 Inf）",
        }
    }
}

impl core::fmt::Display for TiltEqError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for TiltEqError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossoverTopology {
    OnePoleTilt,
    LinkwitzRiley2,
    LinkwitzRiley4,
}

impl CrossoverTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::OnePoleTilt => "一阶对称倾斜（6 dB/oct）",
            Self::LinkwitzRiley2 => "二阶林克维茨-赖利（12 dB/oct）",
            Self::LinkwitzRiley4 => "四阶林克维茨-赖利（24 dB/oct）",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnergyConservationMode {
    Disabled,
    PerBandPower,
    MatrixFrobenius,
    LoudnessPivotLocked,
}

impl EnergyConservationMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disabled => "关闭能量守恒补偿",
            Self::PerBandPower => "分频带功率归一化",
            Self::MatrixFrobenius => "正交矩阵弗罗贝尼乌斯守恒",
            Self::LoudnessPivotLocked => "枢轴响度锁定守恒",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MsTiltConfig {
    pub sample_rate: f64,
    pub mid_pivot_hz: f64,
    pub side_pivot_hz: f64,
    pub mid_tilt_db: f64,
    pub side_tilt_db: f64,
    pub shelf_q: f64,
    pub stereo_width: f64,
    pub ms_matrix_gain: f64,
    pub topology: CrossoverTopology,
    pub energy_mode: EnergyConservationMode,
    pub smoothing_coeff: f64,
}

impl Default for MsTiltConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            mid_pivot_hz: 900.0,
            side_pivot_hz: 1_200.0,
            mid_tilt_db: 0.0,
            side_tilt_db: 0.0,
            shelf_q: SQRT_HALF,
            stereo_width: 1.0,
            ms_matrix_gain: 1.0,
            topology: CrossoverTopology::LinkwitzRiley4,
            energy_mode: EnergyConservationMode::MatrixFrobenius,
            smoothing_coeff: 0.995,
        }
    }
}

impl MsTiltConfig {
    pub fn validate(&self) -> Result<(), TiltEqError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < 8_000.0
            || self.sample_rate > 384_000.0
        {
            return Err(TiltEqError::InvalidSampleRate);
        }
        let max_pivot = self.sample_rate * 0.45;
        if !self.mid_pivot_hz.is_finite()
            || self.mid_pivot_hz < 20.0
            || self.mid_pivot_hz > max_pivot
        {
            return Err(TiltEqError::InvalidPivotFreq);
        }
        if !self.side_pivot_hz.is_finite()
            || self.side_pivot_hz < 20.0
            || self.side_pivot_hz > max_pivot
        {
            return Err(TiltEqError::InvalidPivotFreq);
        }
        if !self.mid_tilt_db.is_finite() || self.mid_tilt_db < -12.0 || self.mid_tilt_db > 12.0 {
            return Err(TiltEqError::InvalidTiltGainDb);
        }
        if !self.side_tilt_db.is_finite() || self.side_tilt_db < -12.0 || self.side_tilt_db > 12.0 {
            return Err(TiltEqError::InvalidTiltGainDb);
        }
        if !self.shelf_q.is_finite() || self.shelf_q < 0.35 || self.shelf_q > 2.5 {
            return Err(TiltEqError::InvalidShelfSlope);
        }
        if !self.stereo_width.is_finite() || self.stereo_width < 0.0 || self.stereo_width > 2.0 {
            return Err(TiltEqError::InvalidStereoWidth);
        }
        if !self.ms_matrix_gain.is_finite()
            || self.ms_matrix_gain < 0.0
            || self.ms_matrix_gain > 2.0
        {
            return Err(TiltEqError::InvalidMatrixGain);
        }
        if !self.smoothing_coeff.is_finite()
            || self.smoothing_coeff < 0.0
            || self.smoothing_coeff > 0.9999
        {
            return Err(TiltEqError::InvalidSmoothingCoeff);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn lowpass(sample_rate: f64, freq_hz: f64, q: f64) -> Self {
        let omega = TWO_PI * freq_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (one_minus_cos * 0.5) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (one_minus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn highpass(sample_rate: f64, freq_hz: f64, q: f64) -> Self {
        let omega = TWO_PI * freq_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (one_plus_cos * 0.5) * inv_a0,
            b1: -one_plus_cos * inv_a0,
            b2: (one_plus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn response_complex(&self, sample_rate: f64, freq_hz: f64) -> (f64, f64) {
        let omega = TWO_PI * freq_hz / sample_rate;
        let (s1, c1) = sin_cos_f64(-omega);
        let (s2, c2) = sin_cos_f64(-2.0 * omega);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = self.b1 * s1 + self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = self.a1 * s1 + self.a2 * s2;
        let den_mag2 = den_re * den_re + den_im * den_im + EPS_ENERGY;
        (
            (num_re * den_re + num_im * den_im) / den_mag2,
            (num_im * den_re - num_re * den_im) / den_mag2,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct BiquadState {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.coeffs.b0 * x + self.z1;
        self.z1 = self.coeffs.b1 * x - self.coeffs.a1 * y + self.z2;
        self.z2 = self.coeffs.b2 * x - self.coeffs.a2 * y;
        if y.is_finite() { y } else { 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct CrossoverBand {
    topology: CrossoverTopology,
    sample_rate: f64,
    pivot_hz: f64,
    shelf_q: f64,
    one_pole_alpha: f64,
    one_pole_z: f64,
    lp1: BiquadState,
    lp2: BiquadState,
    hp1: BiquadState,
    hp2: BiquadState,
}

impl CrossoverBand {
    fn new(sample_rate: f64, pivot_hz: f64, shelf_q: f64, topology: CrossoverTopology) -> Self {
        let one_pole_alpha = 1.0 - exp_f64(-TWO_PI * pivot_hz / sample_rate);
        let q = match topology {
            CrossoverTopology::LinkwitzRiley4 => SQRT_HALF,
            CrossoverTopology::LinkwitzRiley2 | CrossoverTopology::OnePoleTilt => shelf_q,
        };
        let lp_coeffs = BiquadCoeffs::lowpass(sample_rate, pivot_hz, q);
        let hp_coeffs = BiquadCoeffs::highpass(sample_rate, pivot_hz, q);
        Self {
            topology,
            sample_rate,
            pivot_hz,
            shelf_q,
            one_pole_alpha,
            one_pole_z: 0.0,
            lp1: BiquadState::new(lp_coeffs),
            lp2: BiquadState::new(lp_coeffs),
            hp1: BiquadState::new(hp_coeffs),
            hp2: BiquadState::new(hp_coeffs),
        }
    }

    fn update(
        &mut self,
        sample_rate: f64,
        pivot_hz: f64,
        shelf_q: f64,
        topology: CrossoverTopology,
    ) {
        self.topology = topology;
        self.sample_rate = sample_rate;
        self.pivot_hz = pivot_hz;
        self.shelf_q = shelf_q;
        self.one_pole_alpha = 1.0 - exp_f64(-TWO_PI * pivot_hz / sample_rate);
        let q = match topology {
            CrossoverTopology::LinkwitzRiley4 => SQRT_HALF,
            CrossoverTopology::LinkwitzRiley2 | CrossoverTopology::OnePoleTilt => shelf_q,
        };
        let lp_coeffs = BiquadCoeffs::lowpass(sample_rate, pivot_hz, q);
        let hp_coeffs = BiquadCoeffs::highpass(sample_rate, pivot_hz, q);
        self.lp1.set_coeffs(lp_coeffs);
        self.lp2.set_coeffs(lp_coeffs);
        self.hp1.set_coeffs(hp_coeffs);
        self.hp2.set_coeffs(hp_coeffs);
    }

    fn reset(&mut self) {
        self.one_pole_z = 0.0;
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    fn split(&mut self, x: f64) -> (f64, f64) {
        match self.topology {
            CrossoverTopology::OnePoleTilt => {
                self.one_pole_z += self.one_pole_alpha * (x - self.one_pole_z);
                if !self.one_pole_z.is_finite() {
                    self.one_pole_z = 0.0;
                }
                (self.one_pole_z, x - self.one_pole_z)
            }
            CrossoverTopology::LinkwitzRiley2 => {
                let low = self.lp1.process(x);
                let high = -self.hp1.process(x);
                (low, high)
            }
            CrossoverTopology::LinkwitzRiley4 => {
                let low = self.lp2.process(self.lp1.process(x));
                let high = self.hp2.process(self.hp1.process(x));
                (low, high)
            }
        }
    }

    fn combined_magnitude(&self, freq_hz: f64, low_gain: f64, high_gain: f64) -> f64 {
        match self.topology {
            CrossoverTopology::OnePoleTilt => {
                let omega = TWO_PI * freq_hz / self.sample_rate;
                let (s, c) = sin_cos_f64(-omega);
                let b = self.one_pole_alpha;
                let a1 = -(1.0 - b);
                let den_re = 1.0 + a1 * c;
                let den_im = a1 * s;
                let den_mag2 = den_re * den_re + den_im * den_im + EPS_ENERGY;
                let lp_re = b * den_re / den_mag2;
                let lp_im = -b * den_im / den_mag2;
                let hp_re = 1.0 - lp_re;
                let hp_im = -lp_im;
                let re = low_gain * lp_re + high_gain * hp_re;
                let im = low_gain * lp_im + high_gain * hp_im;
                sqrt_f64(re * re + im * im)
            }
            CrossoverTopology::LinkwitzRiley2 => {
                let (lp_re, lp_im) = self.lp1.coeffs.response_complex(self.sample_rate, freq_hz);
                let (hp_re, hp_im) = self.hp1.coeffs.response_complex(self.sample_rate, freq_hz);
                let re = low_gain * lp_re - high_gain * hp_re;
                let im = low_gain * lp_im - high_gain * hp_im;
                sqrt_f64(re * re + im * im)
            }
            CrossoverTopology::LinkwitzRiley4 => {
                let (l1_re, l1_im) = self.lp1.coeffs.response_complex(self.sample_rate, freq_hz);
                let (h1_re, h1_im) = self.hp1.coeffs.response_complex(self.sample_rate, freq_hz);
                let lp_re = l1_re * l1_re - l1_im * l1_im;
                let lp_im = 2.0 * l1_re * l1_im;
                let hp_re = h1_re * h1_re - h1_im * h1_im;
                let hp_im = 2.0 * h1_re * h1_im;
                let re = low_gain * lp_re + high_gain * hp_re;
                let im = low_gain * lp_im + high_gain * hp_im;
                sqrt_f64(re * re + im * im)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnergyMatrixSnapshot {
    pub m00: f64,
    pub m01: f64,
    pub m10: f64,
    pub m11: f64,
    pub frobenius_norm: f64,
    pub determinant: f64,
    pub mid_compensation_gain: f64,
    pub side_compensation_gain: f64,
    pub overall_compensation_gain: f64,
    pub estimated_power_ratio: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnergyConservationMatrix;

impl EnergyConservationMatrix {
    pub fn encode(left: f64, right: f64) -> (f64, f64) {
        ((left + right) * SQRT_HALF, (left - right) * SQRT_HALF)
    }

    pub fn decode(mid: f64, side: f64) -> (f64, f64) {
        ((mid + side) * SQRT_HALF, (mid - side) * SQRT_HALF)
    }

    pub fn compute_snapshot(
        mid_low_gain: f64,
        mid_high_gain: f64,
        side_low_gain: f64,
        side_high_gain: f64,
        stereo_width: f64,
        ms_matrix_gain: f64,
        mode: EnergyConservationMode,
    ) -> EnergyMatrixSnapshot {
        let mid_power = 0.5 * (mid_low_gain * mid_low_gain + mid_high_gain * mid_high_gain);
        let side_power = 0.5
            * (side_low_gain * side_low_gain + side_high_gain * side_high_gain)
            * stereo_width
            * stereo_width;
        let raw_power_ratio = 0.5 * (mid_power + side_power);

        let (mid_comp, side_comp, overall_comp) = match mode {
            EnergyConservationMode::Disabled => (1.0, 1.0, 1.0),
            EnergyConservationMode::PerBandPower => {
                let mc = if mid_power > EPS_ENERGY {
                    1.0 / sqrt_f64(mid_power)
                } else {
                    1.0
                };
                let sc = if side_power > EPS_ENERGY {
                    let target_side = if stereo_width > EPS_ENERGY {
                        stereo_width
                    } else {
                        0.0
                    };
                    target_side / sqrt_f64(side_power)
                } else {
                    1.0
                };
                (mc, sc, 1.0)
            }
            EnergyConservationMode::MatrixFrobenius => {
                let norm_scale = if raw_power_ratio > EPS_ENERGY {
                    1.0 / sqrt_f64(raw_power_ratio)
                } else {
                    1.0
                };
                (1.0, 1.0, norm_scale)
            }
            EnergyConservationMode::LoudnessPivotLocked => {
                let mid_pivot_g = 0.5 * (mid_low_gain + mid_high_gain);
                let side_pivot_g = 0.5 * (side_low_gain + side_high_gain);
                let mc = if mid_pivot_g > EPS_ENERGY {
                    1.0 / mid_pivot_g
                } else {
                    1.0
                };
                let sc = if side_pivot_g > EPS_ENERGY {
                    1.0 / side_pivot_g
                } else {
                    1.0
                };
                let post_power = 0.5 * (mid_power * mc * mc + side_power * sc * sc);
                let overall = if post_power > EPS_ENERGY {
                    1.0 / sqrt_f64(post_power)
                } else {
                    1.0
                };
                (mc, sc, overall)
            }
        };

        let g_mid = ms_matrix_gain * overall_comp * mid_comp;
        let g_side = ms_matrix_gain * overall_comp * side_comp * stereo_width;
        let m00 = SQRT_HALF * g_mid;
        let m01 = SQRT_HALF * g_mid;
        let m10 = SQRT_HALF * g_side;
        let m11 = -SQRT_HALF * g_side;
        let frobenius_norm = sqrt_f64(m00 * m00 + m01 * m01 + m10 * m10 + m11 * m11);
        let determinant = m00 * m11 - m01 * m10;

        EnergyMatrixSnapshot {
            m00,
            m01,
            m10,
            m11,
            frobenius_norm,
            determinant,
            mid_compensation_gain: mid_comp,
            side_compensation_gain: side_comp,
            overall_compensation_gain: overall_comp,
            estimated_power_ratio: raw_power_ratio,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltEqTelemetry {
    pub input_energy: f64,
    pub output_energy: f64,
    pub energy_ratio: f64,
    pub mid_low_rms: f64,
    pub mid_high_rms: f64,
    pub side_low_rms: f64,
    pub side_high_rms: f64,
    pub mid_pivot_gain_db: f64,
    pub side_pivot_gain_db: f64,
    pub matrix_frobenius_norm: f64,
    pub matrix_determinant: f64,
    pub compensation_gain: f64,
    pub frames_processed: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct MidSideTiltEqCrossover {
    config: MsTiltConfig,
    mid_crossover: CrossoverBand,
    side_crossover: CrossoverBand,
    mid_low_gain_target: f64,
    mid_high_gain_target: f64,
    side_low_gain_target: f64,
    side_high_gain_target: f64,
    mid_low_gain_cur: f64,
    mid_high_gain_cur: f64,
    side_low_gain_cur: f64,
    side_high_gain_cur: f64,
    comp_gain_cur: f64,
    matrix_snapshot: EnergyMatrixSnapshot,
    acc_in_energy: f64,
    acc_out_energy: f64,
    acc_mid_low_sq: f64,
    acc_mid_high_sq: f64,
    acc_side_low_sq: f64,
    acc_side_high_sq: f64,
    frames_processed: u64,
}

impl MidSideTiltEqCrossover {
    pub fn new(config: MsTiltConfig) -> Result<Self, TiltEqError> {
        config.validate()?;
        let mid_low = db_to_linear(-0.5 * config.mid_tilt_db);
        let mid_high = db_to_linear(0.5 * config.mid_tilt_db);
        let side_low = db_to_linear(-0.5 * config.side_tilt_db);
        let side_high = db_to_linear(0.5 * config.side_tilt_db);
        let matrix_snapshot = EnergyConservationMatrix::compute_snapshot(
            mid_low,
            mid_high,
            side_low,
            side_high,
            config.stereo_width,
            config.ms_matrix_gain,
            config.energy_mode,
        );
        let mid_crossover = CrossoverBand::new(
            config.sample_rate,
            config.mid_pivot_hz,
            config.shelf_q,
            config.topology,
        );
        let side_crossover = CrossoverBand::new(
            config.sample_rate,
            config.side_pivot_hz,
            config.shelf_q,
            config.topology,
        );
        Ok(Self {
            config,
            mid_crossover,
            side_crossover,
            mid_low_gain_target: mid_low,
            mid_high_gain_target: mid_high,
            side_low_gain_target: side_low,
            side_high_gain_target: side_high,
            mid_low_gain_cur: mid_low,
            mid_high_gain_cur: mid_high,
            side_low_gain_cur: side_low,
            side_high_gain_cur: side_high,
            comp_gain_cur: matrix_snapshot.overall_compensation_gain,
            matrix_snapshot,
            acc_in_energy: 0.0,
            acc_out_energy: 0.0,
            acc_mid_low_sq: 0.0,
            acc_mid_high_sq: 0.0,
            acc_side_low_sq: 0.0,
            acc_side_high_sq: 0.0,
            frames_processed: 0,
        })
    }

    pub fn config(&self) -> MsTiltConfig {
        self.config
    }

    pub fn update_config(&mut self, config: MsTiltConfig) -> Result<(), TiltEqError> {
        config.validate()?;
        self.config = config;
        self.mid_crossover.update(
            config.sample_rate,
            config.mid_pivot_hz,
            config.shelf_q,
            config.topology,
        );
        self.side_crossover.update(
            config.sample_rate,
            config.side_pivot_hz,
            config.shelf_q,
            config.topology,
        );
        self.mid_low_gain_target = db_to_linear(-0.5 * config.mid_tilt_db);
        self.mid_high_gain_target = db_to_linear(0.5 * config.mid_tilt_db);
        self.side_low_gain_target = db_to_linear(-0.5 * config.side_tilt_db);
        self.side_high_gain_target = db_to_linear(0.5 * config.side_tilt_db);
        self.matrix_snapshot = EnergyConservationMatrix::compute_snapshot(
            self.mid_low_gain_target,
            self.mid_high_gain_target,
            self.side_low_gain_target,
            self.side_high_gain_target,
            config.stereo_width,
            config.ms_matrix_gain,
            config.energy_mode,
        );
        Ok(())
    }

    pub fn reset(&mut self) {
        self.mid_crossover.reset();
        self.side_crossover.reset();
        self.mid_low_gain_cur = self.mid_low_gain_target;
        self.mid_high_gain_cur = self.mid_high_gain_target;
        self.side_low_gain_cur = self.side_low_gain_target;
        self.side_high_gain_cur = self.side_high_gain_target;
        self.comp_gain_cur = self.matrix_snapshot.overall_compensation_gain;
        self.acc_in_energy = 0.0;
        self.acc_out_energy = 0.0;
        self.acc_mid_low_sq = 0.0;
        self.acc_mid_high_sq = 0.0;
        self.acc_side_low_sq = 0.0;
        self.acc_side_high_sq = 0.0;
        self.frames_processed = 0;
    }

    pub fn energy_matrix(&self) -> EnergyMatrixSnapshot {
        self.matrix_snapshot
    }

    pub fn pivot_response_db(
        &self,
        channel_is_side: bool,
        freq_hz: f64,
    ) -> Result<f64, TiltEqError> {
        let max_freq = self.config.sample_rate * 0.49;
        if !freq_hz.is_finite() || freq_hz < 1.0 || freq_hz > max_freq {
            return Err(TiltEqError::InvalidPivotFreq);
        }
        let mag = if channel_is_side {
            self.side_crossover.combined_magnitude(
                freq_hz,
                self.side_low_gain_target,
                self.side_high_gain_target,
            ) * self.matrix_snapshot.side_compensation_gain
                * self.matrix_snapshot.overall_compensation_gain
                * self.config.stereo_width
                * self.config.ms_matrix_gain
        } else {
            self.mid_crossover.combined_magnitude(
                freq_hz,
                self.mid_low_gain_target,
                self.mid_high_gain_target,
            ) * self.matrix_snapshot.mid_compensation_gain
                * self.matrix_snapshot.overall_compensation_gain
                * self.config.ms_matrix_gain
        };
        Ok(linear_to_db(mag))
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> Result<(f64, f64), TiltEqError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(TiltEqError::NonFiniteSample);
        }
        let c = self.config.smoothing_coeff;
        let one_minus_c = 1.0 - c;
        self.mid_low_gain_cur = c * self.mid_low_gain_cur + one_minus_c * self.mid_low_gain_target;
        self.mid_high_gain_cur =
            c * self.mid_high_gain_cur + one_minus_c * self.mid_high_gain_target;
        self.side_low_gain_cur =
            c * self.side_low_gain_cur + one_minus_c * self.side_low_gain_target;
        self.side_high_gain_cur =
            c * self.side_high_gain_cur + one_minus_c * self.side_high_gain_target;
        self.comp_gain_cur =
            c * self.comp_gain_cur + one_minus_c * self.matrix_snapshot.overall_compensation_gain;

        let (mid_in, side_in) = EnergyConservationMatrix::encode(left, right);
        let (mid_low, mid_high) = self.mid_crossover.split(mid_in);
        let (side_low, side_high) = self.side_crossover.split(side_in);

        let mid_tilted = mid_low * self.mid_low_gain_cur + mid_high * self.mid_high_gain_cur;
        let side_tilted = side_low * self.side_low_gain_cur + side_high * self.side_high_gain_cur;

        let mid_out = mid_tilted
            * self.matrix_snapshot.mid_compensation_gain
            * self.comp_gain_cur
            * self.config.ms_matrix_gain;
        let side_out = side_tilted
            * self.matrix_snapshot.side_compensation_gain
            * self.comp_gain_cur
            * self.config.stereo_width
            * self.config.ms_matrix_gain;

        let (out_l, out_r) = EnergyConservationMatrix::decode(mid_out, side_out);
        let safe_l = clamp_f64(out_l, -64.0, 64.0);
        let safe_r = clamp_f64(out_r, -64.0, 64.0);

        self.acc_in_energy += left * left + right * right;
        self.acc_out_energy += safe_l * safe_l + safe_r * safe_r;
        self.acc_mid_low_sq += mid_low * mid_low;
        self.acc_mid_high_sq += mid_high * mid_high;
        self.acc_side_low_sq += side_low * side_low;
        self.acc_side_high_sq += side_high * side_high;
        self.frames_processed += 1;

        Ok((safe_l, safe_r))
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<TiltEqTelemetry, TiltEqError> {
        if left.len() != right.len() {
            return Err(TiltEqError::InvalidFrameLength);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) = self.process_frame(left[i], right[i])?;
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(self.telemetry())
    }

    pub fn process_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<TiltEqTelemetry, TiltEqError> {
        if left.len() != right.len() {
            return Err(TiltEqError::InvalidFrameLength);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) = self.process_frame(left[i] as f64, right[i] as f64)?;
            left[i] = out_l as f32;
            right[i] = out_r as f32;
            i += 1;
        }
        Ok(self.telemetry())
    }

    pub fn telemetry(&self) -> TiltEqTelemetry {
        let inv_n = if self.frames_processed > 0 {
            1.0 / (self.frames_processed as f64)
        } else {
            0.0
        };
        let energy_ratio = if self.acc_in_energy > EPS_ENERGY {
            self.acc_out_energy / self.acc_in_energy
        } else {
            1.0
        };
        let mid_pivot_gain_db = self
            .pivot_response_db(false, self.config.mid_pivot_hz)
            .unwrap_or(0.0);
        let side_pivot_gain_db = self
            .pivot_response_db(true, self.config.side_pivot_hz)
            .unwrap_or(0.0);
        TiltEqTelemetry {
            input_energy: self.acc_in_energy,
            output_energy: self.acc_out_energy,
            energy_ratio,
            mid_low_rms: sqrt_f64(self.acc_mid_low_sq * inv_n),
            mid_high_rms: sqrt_f64(self.acc_mid_high_sq * inv_n),
            side_low_rms: sqrt_f64(self.acc_side_low_sq * inv_n),
            side_high_rms: sqrt_f64(self.acc_side_high_sq * inv_n),
            mid_pivot_gain_db,
            side_pivot_gain_db,
            matrix_frobenius_norm: self.matrix_snapshot.frobenius_norm,
            matrix_determinant: self.matrix_snapshot.determinant,
            compensation_gain: self.comp_gain_cur,
            frames_processed: self.frames_processed,
        }
    }
}

pub fn pivot_frequency_ratio(mid_pivot_hz: f64, side_pivot_hz: f64) -> Result<f64, TiltEqError> {
    if !mid_pivot_hz.is_finite()
        || !side_pivot_hz.is_finite()
        || mid_pivot_hz <= 0.0
        || side_pivot_hz <= 0.0
    {
        return Err(TiltEqError::InvalidPivotFreq);
    }
    Ok(side_pivot_hz / mid_pivot_hz)
}

pub fn energy_delta_db(input_energy: f64, output_energy: f64) -> f64 {
    if !input_energy.is_finite()
        || !output_energy.is_finite()
        || input_energy <= EPS_ENERGY
        || output_energy <= EPS_ENERGY
    {
        return 0.0;
    }
    10.0 * ln_f64(output_energy / input_energy) / LN10
}

pub fn is_matrix_energy_balanced(snapshot: &EnergyMatrixSnapshot, tolerance: f64) -> bool {
    if !tolerance.is_finite() || tolerance < 0.0 {
        return false;
    }
    abs_f64(snapshot.frobenius_norm - SQRT_2) <= tolerance
}

#[cfg(test)]
mod tests;
