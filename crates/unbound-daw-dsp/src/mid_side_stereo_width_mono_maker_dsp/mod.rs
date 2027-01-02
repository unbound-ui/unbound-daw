#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const MAX_CROSSOVER_HZ: f64 = 2_000.0;
const MAX_CROSSOVER_NYQUIST_RATIO: f64 = 0.4;
const MIN_WIDTH: f64 = 0.0;
const MAX_WIDTH: f64 = 2.0;
const MIN_BALANCE: f64 = -1.0;
const MAX_BALANCE: f64 = 1.0;
const MIN_SMOOTHING_MS: f64 = 0.5;
const MAX_SMOOTHING_MS: f64 = 500.0;
const MIN_CORRELATION_WINDOW_MS: f64 = 10.0;
const MAX_CORRELATION_WINDOW_MS: f64 = 2_000.0;
const COMPENSATOR_ATTACK_MS: f64 = 8.0;
const COMPENSATOR_RELEASE_MS: f64 = 120.0;
const DENORMAL_FLOOR: f64 = 1.0e-30;
const EPSILON_POWER: f64 = 1.0e-18;
const SILENCE_LINEAR_FLOOR: f64 = 1.0e-6;
const SILENCE_DBFS: f64 = -120.0;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const SQRT_2: f64 = core::f64::consts::SQRT_2;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;

const IDX_MONO: usize = 0;
const IDX_WIDTH: usize = 1;
const IDX_MID_GAIN: usize = 2;
const IDX_SIDE_GAIN: usize = 3;
const IDX_BALANCE: usize = 4;
const IDX_OUT_GAIN: usize = 5;

const METER_IN: usize = 0;
const METER_OUT: usize = 1;
const METER_LOW: usize = 2;
const METER_HIGH: usize = 3;

#[inline]
pub fn sanitize_f64(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

#[inline]
pub fn flush_denormal_f64(value: f64) -> f64 {
    if !value.is_finite() || (value > -DENORMAL_FLOOR && value < DENORMAL_FLOOR) {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_f32(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[inline]
pub fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

pub fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    if raw_exp == 0 {
        return sqrt_f64(x * 1.801_439_850_948_198_4e16) * 7.450_580_596_923_828e-9;
    }
    let exp = raw_exp - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    let half_exp = if (exp & 1) != 0 {
        m *= 2.0;
        (exp - 1) >> 1
    } else {
        exp >> 1
    };
    let mut y = 0.5 * (m + 1.0);
    let mut iter = 0u8;
    while iter < 7 {
        y = 0.5 * (y + m / y);
        iter += 1;
    }
    y * f64::from_bits(((half_exp + 1023) as u64) << 52)
}

pub fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let turns = x / TAU;
    let whole = if turns >= 0.0 {
        (turns + 0.5) as i64
    } else {
        (turns - 0.5) as i64
    };
    let reduced = x - (whole as f64) * TAU;
    let qf = reduced / FRAC_PI_2;
    let quad = if qf >= 0.0 {
        (qf + 0.5) as i64
    } else {
        (qf - 0.5) as i64
    };
    let r = reduced - (quad as f64) * FRAC_PI_2;
    let r2 = r * r;

    let sin_r = r
        * (1.0
            - r2 * (1.0 / 6.0
                - r2 * (1.0 / 120.0
                    - r2 * (1.0 / 5_040.0
                        - r2 * (1.0 / 362_880.0
                            - r2 * (1.0 / 39_916_800.0
                                - r2 * (1.0 / 6_227_020_800.0
                                    - r2 * (1.0 / 1_307_674_368_000.0))))))));

    let cos_r = 1.0
        - r2 * (0.5
            - r2 * (1.0 / 24.0
                - r2 * (1.0 / 720.0
                    - r2 * (1.0 / 40_320.0
                        - r2 * (1.0 / 3_628_800.0
                            - r2 * (1.0 / 479_001_600.0 - r2 * (1.0 / 87_178_291_200.0)))))));

    match quad.rem_euclid(4) {
        0 => (sin_r, cos_r),
        1 => (cos_r, -sin_r),
        2 => (-sin_r, -cos_r),
        _ => (-cos_r, sin_r),
    }
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() || x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let kf = x / LN_2;
    let k = if kf >= 0.0 {
        (kf + 0.5) as i32
    } else {
        (kf - 0.5) as i32
    };
    let r = x - (k as f64) * LN_2;
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut n = 1u32;
    while n <= 14 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    sum * f64::from_bits(((k + 1023) as u64) << 52)
}

pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -1_000.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    if raw_exp == 0 {
        return ln_f64(x * 1.801_439_850_948_198_4e16) - 54.0 * LN_2;
    }
    let mut exp = raw_exp - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut acc = 0.0;
    let mut denom = 1.0;
    let mut step = 0u8;
    while step < 11 {
        acc += power / denom;
        power *= t2;
        denom += 2.0;
        step += 1;
    }
    (exp as f64) * LN_2 + 2.0 * acc
}

pub fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

pub fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

pub fn db_to_linear_f64(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    if db <= SILENCE_DBFS {
        return 0.0;
    }
    pow10_f64(db * 0.05)
}

pub fn linear_to_db_f64(linear: f64) -> f64 {
    if !linear.is_finite() {
        return SILENCE_DBFS;
    }
    let mag = if linear < 0.0 { -linear } else { linear };
    if mag <= SILENCE_LINEAR_FLOOR {
        return SILENCE_DBFS;
    }
    let db = 20.0 * log10_f64(mag);
    if db < SILENCE_DBFS { SILENCE_DBFS } else { db }
}

pub fn power_to_db_f64(power: f64) -> f64 {
    if !power.is_finite() || power <= SILENCE_LINEAR_FLOOR * SILENCE_LINEAR_FLOOR {
        return SILENCE_DBFS;
    }
    let db = 10.0 * log10_f64(power);
    if db < SILENCE_DBFS { SILENCE_DBFS } else { db }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum MonoMakerError {
    InvalidSampleRate,
    InvalidCrossoverFrequency,
    InvalidWidth,
    InvalidMonoAmount,
    InvalidGainDb,
    InvalidBalance,
    InvalidMaxCompensationDb,
    InvalidSmoothingTimeMs,
    InvalidCorrelationWindowMs,
    InvalidPhaseWarningThreshold,
    MismatchedChannelBuffers,
    OddInterleavedLength,
}

impl MonoMakerError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCrossoverFrequency => {
                "分频频率必须为有限数值且位于 20 Hz 至 2000 Hz 之间，且低于奈奎斯特频率的 40%"
            }
            Self::InvalidWidth => "高频立体声宽度必须为有限数值且位于 0.0 至 2.0 之间",
            Self::InvalidMonoAmount => "低频单声道收束量必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidGainDb => "增益参数必须为有限数值且位于 -24.0 dB 至 +24.0 dB 之间",
            Self::InvalidBalance => "立体声平衡参数必须为有限数值且位于 -1.0 至 +1.0 之间",
            Self::InvalidMaxCompensationDb => {
                "低频能量补偿上限必须为有限数值且位于 0.0 dB 至 +6.0 dB 之间"
            }
            Self::InvalidSmoothingTimeMs => {
                "参数平滑时间常数必须为有限数值且位于 0.5 ms 至 500.0 ms 之间"
            }
            Self::InvalidCorrelationWindowMs => {
                "相位相关性积分窗口必须为有限数值且位于 10.0 ms 至 2000.0 ms 之间"
            }
            Self::InvalidPhaseWarningThreshold => {
                "相位相关性告警阈值必须为有限数值且位于 -1.0 至 +1.0 之间"
            }
            Self::MismatchedChannelBuffers => "左右声道缓冲区长度不一致，无法执行立体声块处理",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数，无法配对左右声道样本",
        }
    }
}

impl fmt::Display for MonoMakerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum MonoMakerCurve {
    Linear,
    Smoothstep,
    Cosine,
    HardMono,
}

impl MonoMakerCurve {
    pub fn apply(self, amount: f64) -> f64 {
        let a = clamp_f64(sanitize_f64(amount), 0.0, 1.0);
        match self {
            Self::Linear => a,
            Self::Smoothstep => a * a * (3.0 - 2.0 * a),
            Self::Cosine => {
                let (_, c) = sin_cos_f64(a * PI);
                0.5 * (1.0 - c)
            }
            Self::HardMono => {
                if a > 0.0 {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum LowEnergyCompensationMode {
    Off,
    StaticConstantPower,
    AdaptiveRms,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum WidthMatrixLaw {
    Standard,
    ConstantPower,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum MonitorMode {
    Stereo,
    MidOnly,
    SideOnly,
    LowBandOnly,
    HighBandOnly,
    MonoSum,
    Bypass,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct MonoMakerConfig {
    pub crossover_hz: f64,
    pub mono_maker_amount: f64,
    pub mono_maker_curve: MonoMakerCurve,
    pub low_energy_compensation: LowEnergyCompensationMode,
    pub max_compensation_db: f64,
    pub high_width: f64,
    pub width_law: WidthMatrixLaw,
    pub mid_gain_db: f64,
    pub side_gain_db: f64,
    pub stereo_balance: f64,
    pub output_gain_db: f64,
    pub smoothing_time_ms: f64,
    pub correlation_window_ms: f64,
    pub phase_warning_threshold: f64,
    pub monitor_mode: MonitorMode,
}

impl Default for MonoMakerConfig {
    fn default() -> Self {
        Self {
            crossover_hz: 120.0,
            mono_maker_amount: 1.0,
            mono_maker_curve: MonoMakerCurve::Smoothstep,
            low_energy_compensation: LowEnergyCompensationMode::AdaptiveRms,
            max_compensation_db: 3.0,
            high_width: 1.0,
            width_law: WidthMatrixLaw::Standard,
            mid_gain_db: 0.0,
            side_gain_db: 0.0,
            stereo_balance: 0.0,
            output_gain_db: 0.0,
            smoothing_time_ms: 15.0,
            correlation_window_ms: 300.0,
            phase_warning_threshold: 0.0,
            monitor_mode: MonitorMode::Stereo,
        }
    }
}

fn check_range(val: f64, lo: f64, hi: f64, err: MonoMakerError) -> Result<(), MonoMakerError> {
    if !val.is_finite() || val < lo || val > hi {
        Err(err)
    } else {
        Ok(())
    }
}

impl MonoMakerConfig {
    pub fn transparent_passthrough() -> Self {
        Self {
            mono_maker_amount: 0.0,
            mono_maker_curve: MonoMakerCurve::Linear,
            low_energy_compensation: LowEnergyCompensationMode::Off,
            max_compensation_db: 0.0,
            ..Self::default()
        }
    }

    pub fn mastering_tight_bass() -> Self {
        Self {
            crossover_hz: 110.0,
            high_width: 1.15,
            width_law: WidthMatrixLaw::ConstantPower,
            side_gain_db: 0.5,
            ..Self::default()
        }
    }

    pub fn vinyl_safe_cut() -> Self {
        Self {
            crossover_hz: 160.0,
            mono_maker_curve: MonoMakerCurve::HardMono,
            high_width: 0.95,
            width_law: WidthMatrixLaw::ConstantPower,
            side_gain_db: -0.5,
            smoothing_time_ms: 20.0,
            correlation_window_ms: 250.0,
            phase_warning_threshold: 0.1,
            ..Self::default()
        }
    }

    pub fn validate(&self, sr: f64) -> Result<(), MonoMakerError> {
        type E = MonoMakerError;
        let nyq = sr * 0.5 * MAX_CROSSOVER_NYQUIST_RATIO;
        let fc_hi = if MAX_CROSSOVER_HZ < nyq {
            MAX_CROSSOVER_HZ
        } else {
            nyq
        };
        let c = check_range;
        c(sr, 8_000.0, 384_000.0, E::InvalidSampleRate)?;
        c(self.crossover_hz, 20.0, fc_hi, E::InvalidCrossoverFrequency)?;
        c(self.mono_maker_amount, 0.0, 1.0, E::InvalidMonoAmount)?;
        c(self.high_width, 0.0, 2.0, E::InvalidWidth)?;
        c(self.mid_gain_db, -24.0, 24.0, E::InvalidGainDb)?;
        c(self.side_gain_db, -24.0, 24.0, E::InvalidGainDb)?;
        c(self.output_gain_db, -24.0, 24.0, E::InvalidGainDb)?;
        c(self.stereo_balance, -1.0, 1.0, E::InvalidBalance)?;
        c(
            self.max_compensation_db,
            0.0,
            6.0,
            E::InvalidMaxCompensationDb,
        )?;
        c(
            self.smoothing_time_ms,
            0.5,
            500.0,
            E::InvalidSmoothingTimeMs,
        )?;
        c(
            self.correlation_window_ms,
            10.0,
            2_000.0,
            E::InvalidCorrelationWindowMs,
        )?;
        c(
            self.phase_warning_threshold,
            -1.0,
            1.0,
            E::InvalidPhaseWarningThreshold,
        )
    }
}

#[inline]
pub fn encode_mid_side(left: f64, right: f64) -> (f64, f64) {
    let l = sanitize_f64(left);
    let r = sanitize_f64(right);
    (0.5 * (l + r), 0.5 * (l - r))
}

#[inline]
pub fn decode_mid_side(mid: f64, side: f64) -> (f64, f64) {
    let m = sanitize_f64(mid);
    let s = sanitize_f64(side);
    (m + s, m - s)
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    fn butterworth_2nd(cutoff_hz: f64, sample_rate_hz: f64, highpass: bool) -> Self {
        let (sin_w, cos_w) = sin_cos_f64(TAU * cutoff_hz / sample_rate_hz);
        let alpha = sin_w / SQRT_2;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let num = if highpass { 1.0 + cos_w } else { 1.0 - cos_w };
        let b1_sign = if highpass { -1.0 } else { 1.0 };
        Self {
            b0: (0.5 * num) * inv_a0,
            b1: (b1_sign * num) * inv_a0,
            b2: (0.5 * num) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn butterworth_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        Self::butterworth_2nd(cutoff_hz, sample_rate_hz, false)
    }

    pub fn butterworth_highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        Self::butterworth_2nd(cutoff_hz, sample_rate_hz, true)
    }

    pub fn frequency_response_complex(&self, freq_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
        let omega = TAU * freq_hz / sample_rate_hz;
        let (sin_1, cos_1) = sin_cos_f64(omega);
        let (sin_2, cos_2) = sin_cos_f64(2.0 * omega);
        let num_re = self.b0 + self.b1 * cos_1 + self.b2 * cos_2;
        let num_im = -(self.b1 * sin_1 + self.b2 * sin_2);
        let den_re = 1.0 + self.a1 * cos_1 + self.a2 * cos_2;
        let den_im = -(self.a1 * sin_1 + self.a2 * sin_2);
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq <= EPSILON_POWER {
            return (0.0, 0.0);
        }
        (
            (num_re * den_re + num_im * den_im) / den_mag_sq,
            (num_im * den_re - num_re * den_im) / den_mag_sq,
        )
    }

    pub fn magnitude_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let (re, im) = self.frequency_response_complex(freq_hz, sample_rate_hz);
        sqrt_f64(re * re + im * im)
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BiquadSection {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl BiquadSection {
    pub fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = self.coeffs.b0 * x + self.z1;
        self.z1 = flush_denormal_f64(self.coeffs.b1 * x - self.coeffs.a1 * y + self.z2);
        self.z2 = flush_denormal_f64(self.coeffs.b2 * x - self.coeffs.a2 * y);
        flush_denormal_f64(y)
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct CrossoverBands {
    pub low_left: f64,
    pub low_right: f64,
    pub high_left: f64,
    pub high_right: f64,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct LinkwitzRiley4Crossover {
    cutoff_hz: f64,
    sample_rate_hz: f64,
    lp: [[BiquadSection; 2]; 2],
    hp: [[BiquadSection; 2]; 2],
}

impl LinkwitzRiley4Crossover {
    pub fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let lp_s = BiquadSection::new(BiquadCoeffs::butterworth_lowpass(cutoff_hz, sample_rate_hz));
        let hp_s = BiquadSection::new(BiquadCoeffs::butterworth_highpass(
            cutoff_hz,
            sample_rate_hz,
        ));
        Self {
            cutoff_hz,
            sample_rate_hz,
            lp: [[lp_s, lp_s], [lp_s, lp_s]],
            hp: [[hp_s, hp_s], [hp_s, hp_s]],
        }
    }

    pub fn update(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.cutoff_hz = cutoff_hz;
        self.sample_rate_hz = sample_rate_hz;
        let lp_c = BiquadCoeffs::butterworth_lowpass(cutoff_hz, sample_rate_hz);
        let hp_c = BiquadCoeffs::butterworth_highpass(cutoff_hz, sample_rate_hz);
        let mut ch = 0usize;
        while ch < 2 {
            self.lp[ch][0].set_coeffs(lp_c);
            self.lp[ch][1].set_coeffs(lp_c);
            self.hp[ch][0].set_coeffs(hp_c);
            self.hp[ch][1].set_coeffs(hp_c);
            ch += 1;
        }
    }

    pub fn reset(&mut self) {
        let mut ch = 0usize;
        while ch < 2 {
            self.lp[ch][0].reset();
            self.lp[ch][1].reset();
            self.hp[ch][0].reset();
            self.hp[ch][1].reset();
            ch += 1;
        }
    }

    pub fn cutoff_hz(&self) -> f64 {
        self.cutoff_hz
    }

    #[inline]
    pub fn process_stereo(&mut self, left: f64, right: f64) -> CrossoverBands {
        let ll = self.lp[0][0].process_sample(left);
        let low_left = self.lp[0][1].process_sample(ll);
        let lr = self.lp[1][0].process_sample(right);
        let low_right = self.lp[1][1].process_sample(lr);
        let hl = self.hp[0][0].process_sample(left);
        let high_left = self.hp[0][1].process_sample(hl);
        let hr = self.hp[1][0].process_sample(right);
        let high_right = self.hp[1][1].process_sample(hr);
        CrossoverBands {
            low_left,
            low_right,
            high_left,
            high_right,
        }
    }

    pub fn low_magnitude_at(&self, freq_hz: f64) -> f64 {
        let m = self.lp[0][0]
            .coeffs
            .magnitude_at(freq_hz, self.sample_rate_hz);
        m * m
    }

    pub fn high_magnitude_at(&self, freq_hz: f64) -> f64 {
        let m = self.hp[0][0]
            .coeffs
            .magnitude_at(freq_hz, self.sample_rate_hz);
        m * m
    }

    pub fn summed_magnitude_at(&self, freq_hz: f64) -> f64 {
        let (lp_re, lp_im) = self.lp[0][0]
            .coeffs
            .frequency_response_complex(freq_hz, self.sample_rate_hz);
        let (hp_re, hp_im) = self.hp[0][0]
            .coeffs
            .frequency_response_complex(freq_hz, self.sample_rate_hz);
        let sum_re = (lp_re * lp_re - lp_im * lp_im) + (hp_re * hp_re - hp_im * hp_im);
        let sum_im = (2.0 * lp_re * lp_im) + (2.0 * hp_re * hp_im);
        sqrt_f64(sum_re * sum_re + sum_im * sum_im)
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    pub fn new(initial: f64, time_ms: f64, sr: f64) -> Self {
        let val = sanitize_f64(initial);
        Self {
            current: val,
            target: val,
            coeff: compute_smoothing_coeff(time_ms, sr),
        }
    }

    pub fn set_time_ms(&mut self, time_ms: f64, sr: f64) {
        self.coeff = compute_smoothing_coeff(time_ms, sr);
    }

    pub fn set_target(&mut self, target: f64) {
        self.target = sanitize_f64(target);
    }

    pub fn snap_to_target(&mut self) {
        self.current = self.target;
    }

    pub fn current(&self) -> f64 {
        self.current
    }

    #[inline]
    pub fn next(&mut self) -> f64 {
        let diff = self.target - self.current;
        if diff > -1.0e-12 && diff < 1.0e-12 {
            self.current = self.target;
        } else {
            self.current += self.coeff * diff;
        }
        self.current
    }
}

fn compute_exp_coeff(time_ms: f64, min_ms: f64, max_ms: f64, sr: f64) -> f64 {
    let samples = clamp_f64(time_ms, min_ms, max_ms) * 0.001 * sr;
    if samples <= 1.0 {
        1.0
    } else {
        1.0 - exp_f64(-1.0 / samples)
    }
}

fn compute_smoothing_coeff(time_ms: f64, sr: f64) -> f64 {
    compute_exp_coeff(time_ms, MIN_SMOOTHING_MS, MAX_SMOOTHING_MS, sr)
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BandCorrelationSnapshot {
    pub correlation: f64,
    pub mid_rms_db: f64,
    pub side_rms_db: f64,
    pub side_to_mid_db: f64,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct StereoCorrelationMeter {
    alpha: f64,
    ema_lr: f64,
    ema_ll: f64,
    ema_rr: f64,
    ema_mm: f64,
    ema_ss: f64,
    min_correlation_hold: f64,
    has_signal: bool,
}

impl StereoCorrelationMeter {
    pub fn new(window_ms: f64, sr: f64) -> Self {
        Self {
            alpha: compute_exp_coeff(
                window_ms,
                MIN_CORRELATION_WINDOW_MS,
                MAX_CORRELATION_WINDOW_MS,
                sr,
            ),
            ema_lr: 0.0,
            ema_ll: 0.0,
            ema_rr: 0.0,
            ema_mm: 0.0,
            ema_ss: 0.0,
            min_correlation_hold: 1.0,
            has_signal: false,
        }
    }

    pub fn set_window_ms(&mut self, window_ms: f64, sr: f64) {
        self.alpha = compute_exp_coeff(
            window_ms,
            MIN_CORRELATION_WINDOW_MS,
            MAX_CORRELATION_WINDOW_MS,
            sr,
        );
    }

    pub fn reset(&mut self) {
        let a = self.alpha;
        *self = Self {
            alpha: a,
            ema_lr: 0.0,
            ema_ll: 0.0,
            ema_rr: 0.0,
            ema_mm: 0.0,
            ema_ss: 0.0,
            min_correlation_hold: 1.0,
            has_signal: false,
        };
    }

    #[inline]
    pub fn push(&mut self, left: f64, right: f64) {
        let l = sanitize_f64(left);
        let r = sanitize_f64(right);
        let (m, s) = encode_mid_side(l, r);
        let a = self.alpha;
        let keep = 1.0 - a;
        self.ema_lr = flush_denormal_f64(keep * self.ema_lr + a * (l * r));
        self.ema_ll = flush_denormal_f64(keep * self.ema_ll + a * (l * l));
        self.ema_rr = flush_denormal_f64(keep * self.ema_rr + a * (r * r));
        self.ema_mm = flush_denormal_f64(keep * self.ema_mm + a * (m * m));
        self.ema_ss = flush_denormal_f64(keep * self.ema_ss + a * (s * s));
        if self.ema_ll > EPSILON_POWER && self.ema_rr > EPSILON_POWER {
            let corr = self.correlation();
            if !self.has_signal || corr < self.min_correlation_hold {
                self.min_correlation_hold = corr;
                self.has_signal = true;
            }
        }
    }

    pub fn correlation(&self) -> f64 {
        let denom_sq = self.ema_ll * self.ema_rr;
        if denom_sq <= EPSILON_POWER {
            return 0.0;
        }
        let denom = sqrt_f64(denom_sq);
        if denom <= DENORMAL_FLOOR {
            0.0
        } else {
            clamp_f64(self.ema_lr / denom, -1.0, 1.0)
        }
    }

    pub fn min_correlation_hold(&self) -> f64 {
        if self.has_signal {
            self.min_correlation_hold
        } else {
            0.0
        }
    }

    pub fn snapshot(&self) -> BandCorrelationSnapshot {
        let mid_rms_db = power_to_db_f64(self.ema_mm);
        let side_rms_db = power_to_db_f64(self.ema_ss);
        let side_to_mid_db = if self.ema_mm <= EPSILON_POWER && self.ema_ss <= EPSILON_POWER {
            0.0
        } else if self.ema_mm <= EPSILON_POWER {
            60.0
        } else if self.ema_ss <= EPSILON_POWER {
            -60.0
        } else {
            clamp_f64(side_rms_db - mid_rms_db, -60.0, 60.0)
        };
        BandCorrelationSnapshot {
            correlation: self.correlation(),
            mid_rms_db,
            side_rms_db,
            side_to_mid_db,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
struct LowBandEnergyCompensator {
    attack_coeff: f64,
    release_coeff: f64,
    mid_power_env: f64,
    side_power_env: f64,
    smoothed_gain: f64,
}

impl LowBandEnergyCompensator {
    fn new(sr: f64) -> Self {
        Self {
            attack_coeff: compute_smoothing_coeff(COMPENSATOR_ATTACK_MS, sr),
            release_coeff: compute_smoothing_coeff(COMPENSATOR_RELEASE_MS, sr),
            mid_power_env: 0.0,
            side_power_env: 0.0,
            smoothed_gain: 1.0,
        }
    }

    fn reset(&mut self) {
        self.mid_power_env = 0.0;
        self.side_power_env = 0.0;
        self.smoothed_gain = 1.0;
    }

    #[inline]
    fn compute_mid_gain(
        &mut self,
        mode: LowEnergyCompensationMode,
        low_mid: f64,
        low_side: f64,
        low_side_gain: f64,
        max_comp_linear: f64,
    ) -> f64 {
        let m2 = low_mid * low_mid;
        let s2 = low_side * low_side;
        let cm = if m2 > self.mid_power_env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let cs = if s2 > self.side_power_env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.mid_power_env =
            flush_denormal_f64(self.mid_power_env + cm * (m2 - self.mid_power_env));
        self.side_power_env =
            flush_denormal_f64(self.side_power_env + cs * (s2 - self.side_power_env));

        let removed = clamp_f64(1.0 - low_side_gain * low_side_gain, 0.0, 1.0);
        let target = match mode {
            LowEnergyCompensationMode::Off => 1.0,
            LowEnergyCompensationMode::StaticConstantPower => {
                clamp_f64(sqrt_f64(1.0 + 0.5 * removed), 1.0, max_comp_linear)
            }
            LowEnergyCompensationMode::AdaptiveRms => {
                if removed <= 1.0e-12
                    || self.mid_power_env <= EPSILON_POWER
                    || self.side_power_env <= EPSILON_POWER
                {
                    1.0
                } else {
                    let ratio = self.side_power_env / (self.mid_power_env + EPSILON_POWER);
                    let capped = if ratio > 4.0 { 4.0 } else { ratio };
                    clamp_f64(sqrt_f64(1.0 + removed * capped), 1.0, max_comp_linear)
                }
            }
        };
        let cg = if target > self.smoothed_gain {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.smoothed_gain =
            flush_denormal_f64(self.smoothed_gain + cg * (target - self.smoothed_gain));
        clamp_f64(self.smoothed_gain, 1.0, max_comp_linear)
    }

    fn current_gain(&self) -> f64 {
        self.smoothed_gain
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct MidSideTelemetry {
    pub input_correlation: f64,
    pub output_correlation: f64,
    pub low_band_correlation: f64,
    pub high_band_correlation: f64,
    pub min_output_correlation_hold: f64,
    pub phase_warning_active: bool,
    pub mid_rms_db: f64,
    pub side_rms_db: f64,
    pub side_to_mid_db: f64,
    pub low_side_attenuation_db: f64,
    pub low_energy_compensation_db: f64,
    pub output_peak_left: f64,
    pub output_peak_right: f64,
    pub output_peak_dbfs: f64,
    pub frames_processed: u64,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct MidSideMonoMakerDsp {
    sample_rate_hz: f64,
    config: MonoMakerConfig,
    crossover: LinkwitzRiley4Crossover,
    compensator: LowBandEnergyCompensator,
    smoothers: [OnePoleSmoother; 6],
    max_comp_linear: f64,
    meters: [StereoCorrelationMeter; 4],
    output_peak_left: f64,
    output_peak_right: f64,
    last_low_side_gain: f64,
    frames_processed: u64,
}

impl MidSideMonoMakerDsp {
    pub fn new(sr: f64, config: MonoMakerConfig) -> Result<Self, MonoMakerError> {
        config.validate(sr)?;
        let mono = config.mono_maker_curve.apply(config.mono_maker_amount);
        let t = config.smoothing_time_ms;
        let m = StereoCorrelationMeter::new(config.correlation_window_ms, sr);
        Ok(Self {
            sample_rate_hz: sr,
            config,
            crossover: LinkwitzRiley4Crossover::new(config.crossover_hz, sr),
            compensator: LowBandEnergyCompensator::new(sr),
            smoothers: [
                OnePoleSmoother::new(mono, t, sr),
                OnePoleSmoother::new(config.high_width, t, sr),
                OnePoleSmoother::new(db_to_linear_f64(config.mid_gain_db), t, sr),
                OnePoleSmoother::new(db_to_linear_f64(config.side_gain_db), t, sr),
                OnePoleSmoother::new(config.stereo_balance, t, sr),
                OnePoleSmoother::new(db_to_linear_f64(config.output_gain_db), t, sr),
            ],
            max_comp_linear: db_to_linear_f64(config.max_compensation_db),
            meters: [m, m, m, m],
            output_peak_left: 0.0,
            output_peak_right: 0.0,
            last_low_side_gain: 1.0 - mono,
            frames_processed: 0,
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn config(&self) -> MonoMakerConfig {
        self.config
    }

    pub fn crossover(&self) -> &LinkwitzRiley4Crossover {
        &self.crossover
    }

    pub fn set_config(&mut self, config: MonoMakerConfig) -> Result<(), MonoMakerError> {
        config.validate(self.sample_rate_hz)?;
        let sr = self.sample_rate_hz;
        let xover_changed = (config.crossover_hz - self.config.crossover_hz).abs() > 1.0e-9;
        let smooth_changed =
            (config.smoothing_time_ms - self.config.smoothing_time_ms).abs() > 1.0e-9;
        let win_changed =
            (config.correlation_window_ms - self.config.correlation_window_ms).abs() > 1.0e-9;
        self.config = config;
        self.max_comp_linear = db_to_linear_f64(config.max_compensation_db);
        if xover_changed {
            self.crossover.update(config.crossover_hz, sr);
        }
        if smooth_changed {
            let mut i = 0usize;
            while i < self.smoothers.len() {
                self.smoothers[i].set_time_ms(config.smoothing_time_ms, sr);
                i += 1;
            }
        }
        if win_changed {
            let mut i = 0usize;
            while i < self.meters.len() {
                self.meters[i].set_window_ms(config.correlation_window_ms, sr);
                i += 1;
            }
        }
        self.smoothers[IDX_MONO]
            .set_target(config.mono_maker_curve.apply(config.mono_maker_amount));
        self.smoothers[IDX_WIDTH].set_target(config.high_width);
        self.smoothers[IDX_MID_GAIN].set_target(db_to_linear_f64(config.mid_gain_db));
        self.smoothers[IDX_SIDE_GAIN].set_target(db_to_linear_f64(config.side_gain_db));
        self.smoothers[IDX_BALANCE].set_target(config.stereo_balance);
        self.smoothers[IDX_OUT_GAIN].set_target(db_to_linear_f64(config.output_gain_db));
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sr: f64) -> Result<(), MonoMakerError> {
        self.config.validate(sr)?;
        self.sample_rate_hz = sr;
        self.crossover.update(self.config.crossover_hz, sr);
        self.crossover.reset();
        self.compensator = LowBandEnergyCompensator::new(sr);
        let mut i = 0usize;
        while i < self.smoothers.len() {
            self.smoothers[i].set_time_ms(self.config.smoothing_time_ms, sr);
            i += 1;
        }
        let mut j = 0usize;
        while j < self.meters.len() {
            self.meters[j].set_window_ms(self.config.correlation_window_ms, sr);
            j += 1;
        }
        self.reset_meters();
        Ok(())
    }

    pub fn snap_smoothers(&mut self) {
        let mut i = 0usize;
        while i < self.smoothers.len() {
            self.smoothers[i].snap_to_target();
            i += 1;
        }
    }

    pub fn reset(&mut self) {
        self.crossover.reset();
        self.compensator.reset();
        self.snap_smoothers();
        self.reset_meters();
        self.frames_processed = 0;
    }

    pub fn reset_meters(&mut self) {
        let mut i = 0usize;
        while i < self.meters.len() {
            self.meters[i].reset();
            i += 1;
        }
        self.output_peak_left = 0.0;
        self.output_peak_right = 0.0;
    }

    #[inline]
    pub fn process_sample_f64(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = sanitize_f64(left);
        let in_r = sanitize_f64(right);
        self.meters[METER_IN].push(in_l, in_r);

        let mono_amount = clamp_f64(self.smoothers[IDX_MONO].next(), 0.0, 1.0);
        let width = clamp_f64(self.smoothers[IDX_WIDTH].next(), MIN_WIDTH, MAX_WIDTH);
        let mid_gain = self.smoothers[IDX_MID_GAIN].next();
        let side_gain = self.smoothers[IDX_SIDE_GAIN].next();
        let balance = clamp_f64(self.smoothers[IDX_BALANCE].next(), MIN_BALANCE, MAX_BALANCE);
        let output_gain = self.smoothers[IDX_OUT_GAIN].next();

        let bands = self.crossover.process_stereo(in_l, in_r);
        let (low_m_raw, low_s_raw) = encode_mid_side(bands.low_left, bands.low_right);
        let low_side_gain = clamp_f64(1.0 - mono_amount, 0.0, 1.0);
        self.last_low_side_gain = low_side_gain;

        let comp_gain = self.compensator.compute_mid_gain(
            self.config.low_energy_compensation,
            low_m_raw,
            low_s_raw,
            low_side_gain,
            self.max_comp_linear,
        );
        let low_m_proc = low_m_raw * comp_gain * mid_gain;
        let low_s_proc = low_s_raw * low_side_gain * side_gain;
        let (low_out_l, low_out_r) = decode_mid_side(low_m_proc, low_s_proc);
        self.meters[METER_LOW].push(low_out_l, low_out_r);

        let (high_m_raw, high_s_raw) = encode_mid_side(bands.high_left, bands.high_right);
        let (high_m_w, high_s_w) =
            apply_width_matrix(high_m_raw, high_s_raw, width, self.config.width_law);
        let high_m_proc = high_m_w * mid_gain;
        let high_s_proc = high_s_w * side_gain;
        let (high_out_l, high_out_r) = decode_mid_side(high_m_proc, high_s_proc);
        self.meters[METER_HIGH].push(high_out_l, high_out_r);

        let rec_m = low_m_proc + high_m_proc;
        let rec_s = low_s_proc + high_s_proc;
        let (mon_l, mon_r) = match self.config.monitor_mode {
            MonitorMode::Stereo => decode_mid_side(rec_m, rec_s),
            MonitorMode::MidOnly | MonitorMode::MonoSum => (rec_m, rec_m),
            MonitorMode::SideOnly => (rec_s, -rec_s),
            MonitorMode::LowBandOnly => (low_out_l, low_out_r),
            MonitorMode::HighBandOnly => (high_out_l, high_out_r),
            MonitorMode::Bypass => (in_l, in_r),
        };

        let (out_l, out_r) = if self.config.monitor_mode == MonitorMode::Bypass {
            (mon_l, mon_r)
        } else {
            let (bal_l, bal_r) = balance_gains(balance);
            (
                flush_denormal_f64(mon_l * bal_l * output_gain),
                flush_denormal_f64(mon_r * bal_r * output_gain),
            )
        };

        self.meters[METER_OUT].push(out_l, out_r);
        let abs_l = if out_l < 0.0 { -out_l } else { out_l };
        let abs_r = if out_r < 0.0 { -out_r } else { out_r };
        if abs_l > self.output_peak_left {
            self.output_peak_left = abs_l;
        }
        if abs_r > self.output_peak_right {
            self.output_peak_right = abs_r;
        }
        self.frames_processed = self.frames_processed.saturating_add(1);
        (out_l, out_r)
    }

    #[inline]
    pub fn process_sample_f32(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (l, r) = self.process_sample_f64(sanitize_f32(left) as f64, sanitize_f32(right) as f64);
        (l as f32, r as f32)
    }

    pub fn process_block_in_place_f64(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<MidSideTelemetry, MonoMakerError> {
        if left.len() != right.len() {
            return Err(MonoMakerError::MismatchedChannelBuffers);
        }
        let mut i = 0usize;
        while i < left.len() {
            let (l, r) = self.process_sample_f64(left[i], right[i]);
            left[i] = l;
            right[i] = r;
            i += 1;
        }
        Ok(self.telemetry())
    }

    pub fn process_block_in_place_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<MidSideTelemetry, MonoMakerError> {
        if left.len() != right.len() {
            return Err(MonoMakerError::MismatchedChannelBuffers);
        }
        let mut i = 0usize;
        while i < left.len() {
            let (l, r) = self.process_sample_f32(left[i], right[i]);
            left[i] = l;
            right[i] = r;
            i += 1;
        }
        Ok(self.telemetry())
    }

    pub fn process_interleaved_in_place_f32(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<MidSideTelemetry, MonoMakerError> {
        if (interleaved.len() & 1) != 0 {
            return Err(MonoMakerError::OddInterleavedLength);
        }
        let mut i = 0usize;
        while i < interleaved.len() {
            let (l, r) = self.process_sample_f32(interleaved[i], interleaved[i + 1]);
            interleaved[i] = l;
            interleaved[i + 1] = r;
            i += 2;
        }
        Ok(self.telemetry())
    }

    pub fn telemetry(&self) -> MidSideTelemetry {
        let out_snap = self.meters[METER_OUT].snapshot();
        let peak_max = if self.output_peak_left > self.output_peak_right {
            self.output_peak_left
        } else {
            self.output_peak_right
        };
        let low_side_attenuation_db = if self.last_low_side_gain <= SILENCE_LINEAR_FLOOR {
            SILENCE_DBFS
        } else {
            linear_to_db_f64(self.last_low_side_gain)
        };
        let comp_db = linear_to_db_f64(self.compensator.current_gain());
        let out_corr = out_snap.correlation;

        MidSideTelemetry {
            input_correlation: self.meters[METER_IN].correlation(),
            output_correlation: out_corr,
            low_band_correlation: self.meters[METER_LOW].correlation(),
            high_band_correlation: self.meters[METER_HIGH].correlation(),
            min_output_correlation_hold: self.meters[METER_OUT].min_correlation_hold(),
            phase_warning_active: self.frames_processed > 0
                && out_corr < self.config.phase_warning_threshold,
            mid_rms_db: out_snap.mid_rms_db,
            side_rms_db: out_snap.side_rms_db,
            side_to_mid_db: out_snap.side_to_mid_db,
            low_side_attenuation_db,
            low_energy_compensation_db: if comp_db < 0.0 { 0.0 } else { comp_db },
            output_peak_left: self.output_peak_left,
            output_peak_right: self.output_peak_right,
            output_peak_dbfs: linear_to_db_f64(peak_max),
            frames_processed: self.frames_processed,
        }
    }
}

#[inline]
pub fn apply_width_matrix(mid: f64, side: f64, width: f64, law: WidthMatrixLaw) -> (f64, f64) {
    let w = clamp_f64(sanitize_f64(width), MIN_WIDTH, MAX_WIDTH);
    match law {
        WidthMatrixLaw::Standard => (mid, side * w),
        WidthMatrixLaw::ConstantPower => {
            let norm = SQRT_2 / sqrt_f64(1.0 + w * w);
            (mid * norm, side * w * norm)
        }
    }
}

#[inline]
pub fn balance_gains(balance: f64) -> (f64, f64) {
    let b = clamp_f64(sanitize_f64(balance), MIN_BALANCE, MAX_BALANCE);
    let (sin_a, cos_a) = sin_cos_f64((b + 1.0) * 0.5 * FRAC_PI_2);
    (cos_a * SQRT_2, sin_a * SQRT_2)
}
