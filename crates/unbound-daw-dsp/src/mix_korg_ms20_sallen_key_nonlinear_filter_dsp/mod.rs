#![cfg_attr(not(test), no_std)]

use core::f64::consts::PI;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 10.0;
const MAX_CUTOFF_RATIO: f64 = 0.45;
const MIN_DRIVE_DB: f64 = -12.0;
const MAX_DRIVE_DB: f64 = 24.0;
const MIN_OUTPUT_TRIM_DB: f64 = -24.0;
const MAX_OUTPUT_TRIM_DB: f64 = 12.0;
const MAX_RESONANCE_FEEDBACK: f64 = 2.15;
const DENORMAL_FLUSH_LIMIT: f64 = 1e-24;
const NEWTON_ITERATIONS: usize = 5;
const LN_2: f64 = 0.693_147_180_559_945_3;
const LN_10: f64 = 2.302_585_092_994_046;
const HALF_PI: f64 = PI * 0.5;
const DB_EPSILON: f64 = 1e-12;
const SELF_OSC_THRESHOLD: f64 = 0.85;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ms20FilterError {
    InvalidSampleRate,
    InvalidCutoffFrequency,
    InvalidHighPassCutoff,
    InvalidLowPassCutoff,
    InvalidResonance,
    InvalidDriveDb,
    InvalidOutputTrimDb,
    InvalidMix,
    InvalidOversampling,
    NonFiniteInput,
}

impl fmt::Display for Ms20FilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                f.write_str("采样率无效：必须为有限值且位于 8000 Hz 至 384000 Hz 之间")
            }
            Self::InvalidCutoffFrequency => {
                f.write_str("截止频率无效：必须为有限值且位于 10 Hz 至奈奎斯特安全上限之间")
            }
            Self::InvalidHighPassCutoff => {
                f.write_str("高通截止频率无效：必须为有限值且位于 10 Hz 至奈奎斯特安全上限之间")
            }
            Self::InvalidLowPassCutoff => {
                f.write_str("低通截止频率无效：必须为有限值且位于 10 Hz 至奈奎斯特安全上限之间")
            }
            Self::InvalidResonance => {
                f.write_str("谐振参数无效：必须为有限值且位于 0.0 至 1.0 之间")
            }
            Self::InvalidDriveDb => {
                f.write_str("输入驱动增益无效：必须为有限值且位于 -12 dB 至 +24 dB 之间")
            }
            Self::InvalidOutputTrimDb => {
                f.write_str("输出微调增益无效：必须为有限值且位于 -24 dB 至 +12 dB 之间")
            }
            Self::InvalidMix => f.write_str("干湿比无效：必须为有限值且位于 0.0 至 1.0 之间"),
            Self::InvalidOversampling => {
                f.write_str("过采样倍率无效：仅支持 1 倍、2 倍或 4 倍过采样")
            }
            Self::NonFiniteInput => f.write_str("输入音频采样包含非有限数值（NaN 或无穷大）"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ms20FilterMode {
    LowPass,
    HighPass,
    DualSerialHpLp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ms20DiodeModel {
    SiliconAsymmetric,
    SiliconSymmetric,
    GermaniumSoft,
    LedAggressive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ms20Oversampling {
    X1,
    X2,
    X4,
}

impl Ms20Oversampling {
    pub fn factor(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub fn try_from_factor(factor: usize) -> Result<Self, Ms20FilterError> {
        match factor {
            1 => Ok(Self::X1),
            2 => Ok(Self::X2),
            4 => Ok(Self::X4),
            _ => Err(Ms20FilterError::InvalidOversampling),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ms20FilterParams {
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub hp_cutoff_hz: f64,
    pub hp_resonance: f64,
    pub drive_db: f64,
    pub output_trim_db: f64,
    pub mix: f64,
    pub mode: Ms20FilterMode,
    pub diode_model: Ms20DiodeModel,
    pub oversampling: Ms20Oversampling,
}

impl Default for Ms20FilterParams {
    fn default() -> Self {
        Self {
            cutoff_hz: 1_200.0,
            resonance: 0.35,
            hp_cutoff_hz: 80.0,
            hp_resonance: 0.2,
            drive_db: 0.0,
            output_trim_db: 0.0,
            mix: 1.0,
            mode: Ms20FilterMode::LowPass,
            diode_model: Ms20DiodeModel::SiliconAsymmetric,
            oversampling: Ms20Oversampling::X2,
        }
    }
}

impl Ms20FilterParams {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), Ms20FilterError> {
        validate_sample_rate(sample_rate_hz)?;
        let max_fc = sample_rate_hz * MAX_CUTOFF_RATIO;
        if !self.cutoff_hz.is_finite() || self.cutoff_hz < MIN_CUTOFF_HZ || self.cutoff_hz > max_fc
        {
            return Err(match self.mode {
                Ms20FilterMode::HighPass => Ms20FilterError::InvalidHighPassCutoff,
                Ms20FilterMode::LowPass | Ms20FilterMode::DualSerialHpLp => {
                    Ms20FilterError::InvalidCutoffFrequency
                }
            });
        }
        if !self.hp_cutoff_hz.is_finite()
            || self.hp_cutoff_hz < MIN_CUTOFF_HZ
            || self.hp_cutoff_hz > max_fc
        {
            return Err(Ms20FilterError::InvalidHighPassCutoff);
        }
        if !self.resonance.is_finite() || !(0.0..=1.0).contains(&self.resonance) {
            return Err(Ms20FilterError::InvalidResonance);
        }
        if !self.hp_resonance.is_finite() || !(0.0..=1.0).contains(&self.hp_resonance) {
            return Err(Ms20FilterError::InvalidResonance);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(Ms20FilterError::InvalidDriveDb);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(Ms20FilterError::InvalidOutputTrimDb);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(Ms20FilterError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ms20Telemetry {
    pub peak_in: f64,
    pub peak_out: f64,
    pub max_diode_drive: f64,
    pub is_self_oscillating: bool,
}

impl Default for Ms20Telemetry {
    fn default() -> Self {
        Self {
            peak_in: 0.0,
            peak_out: 0.0,
            max_diode_drive: 0.0,
            is_self_oscillating: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct SallenKeyCore {
    s1: f64,
    s2: f64,
    is_highpass: bool,
}

impl SallenKeyCore {
    fn new(is_highpass: bool) -> Self {
        Self {
            s1: 0.0,
            s2: 0.0,
            is_highpass,
        }
    }

    fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    fn process_sample(
        &mut self,
        input: f64,
        g_coeff: f64,
        k_feedback: f64,
        diode_model: Ms20DiodeModel,
    ) -> (f64, f64) {
        let one_minus_g = 1.0 - g_coeff;
        let big_s1 = self.s1 * one_minus_g;
        let big_s2 = self.s2 * one_minus_g;
        let alpha = g_coeff * one_minus_g;
        let beta = if self.is_highpass {
            big_s2 - g_coeff * big_s1
        } else {
            one_minus_g * big_s1 - big_s2
        };

        let mut u = input;
        let mut max_drive = 0.0_f64;

        for _ in 0..NEWTON_ITERATIONS {
            let bp = alpha * u + beta;
            let fb_in = k_feedback * bp;
            let fb_abs = abs_f64(fb_in);
            if fb_abs > max_drive {
                max_drive = fb_abs;
            }
            let (clipped, d_clip) = diode_clip_with_deriv(fb_in, diode_model);
            let f_val = u - input - clipped;
            let df_val = 1.0 - k_feedback * alpha * d_clip;
            if abs_f64(df_val) < 1e-9 {
                break;
            }
            let step = f_val / df_val;
            u -= step;
            if abs_f64(step) < 1e-11 {
                break;
            }
        }

        let v1 = g_coeff * (u - self.s1);
        let lp1 = v1 + self.s1;
        self.s1 = flush_denormal(lp1 + v1);

        let output = if self.is_highpass {
            let hp1 = u - lp1;
            let v2 = g_coeff * (hp1 - self.s2);
            let lp2 = v2 + self.s2;
            self.s2 = flush_denormal(lp2 + v2);
            hp1 - lp2
        } else {
            let v2 = g_coeff * (lp1 - self.s2);
            let lp2 = v2 + self.s2;
            self.s2 = flush_denormal(lp2 + v2);
            lp2
        };

        (flush_denormal(output), max_drive)
    }
}

#[derive(Debug, Clone, Copy)]
struct Ms20Channel {
    lp_core: SallenKeyCore,
    hp_core: SallenKeyCore,
    prev_input: f64,
}

impl Ms20Channel {
    fn new() -> Self {
        Self {
            lp_core: SallenKeyCore::new(false),
            hp_core: SallenKeyCore::new(true),
            prev_input: 0.0,
        }
    }

    fn reset(&mut self) {
        self.lp_core.reset();
        self.hp_core.reset();
        self.prev_input = 0.0;
    }

    fn process_sample(
        &mut self,
        dry: f64,
        drive_lin: f64,
        trim_lin: f64,
        mix: f64,
        mode: Ms20FilterMode,
        diode_model: Ms20DiodeModel,
        g_main: f64,
        k_main: f64,
        g_hp: f64,
        k_hp: f64,
        oversampling: Ms20Oversampling,
    ) -> (f64, f64) {
        let driven_now = dry * drive_lin;
        let driven_prev = self.prev_input;
        self.prev_input = driven_now;

        let factor = oversampling.factor();
        let inv_factor = 1.0 / (factor as f64);
        let mut acc = 0.0_f64;
        let mut max_diode_drive = 0.0_f64;

        for idx in 1..=factor {
            let t = (idx as f64) * inv_factor;
            let x_os = driven_prev + (driven_now - driven_prev) * t;
            let (y_os, d_os) = match mode {
                Ms20FilterMode::LowPass => {
                    self.lp_core
                        .process_sample(x_os, g_main, k_main, diode_model)
                }
                Ms20FilterMode::HighPass => {
                    self.hp_core
                        .process_sample(x_os, g_main, k_main, diode_model)
                }
                Ms20FilterMode::DualSerialHpLp => {
                    let (hp_out, d_hp) = self.hp_core.process_sample(x_os, g_hp, k_hp, diode_model);
                    let (lp_out, d_lp) =
                        self.lp_core
                            .process_sample(hp_out, g_main, k_main, diode_model);
                    (lp_out, max_f64(d_hp, d_lp))
                }
            };
            acc += y_os;
            if d_os > max_diode_drive {
                max_diode_drive = d_os;
            }
        }

        let wet = (acc * inv_factor) * trim_lin;
        let out = dry * (1.0 - mix) + wet * mix;
        (flush_denormal(out), max_diode_drive)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Ms20StereoFilter {
    sample_rate_hz: f64,
    params: Ms20FilterParams,
    left: Ms20Channel,
    right: Ms20Channel,
    g_main: f64,
    k_main: f64,
    g_hp: f64,
    k_hp: f64,
    drive_lin: f64,
    trim_lin: f64,
    telemetry: Ms20Telemetry,
}

impl Ms20StereoFilter {
    pub fn new(sample_rate_hz: f64, params: Ms20FilterParams) -> Result<Self, Ms20FilterError> {
        params.validate(sample_rate_hz)?;
        let mut instance = Self {
            sample_rate_hz,
            params,
            left: Ms20Channel::new(),
            right: Ms20Channel::new(),
            g_main: 0.0,
            k_main: 0.0,
            g_hp: 0.0,
            k_hp: 0.0,
            drive_lin: 1.0,
            trim_lin: 1.0,
            telemetry: Ms20Telemetry::default(),
        };
        instance.recompute_coefficients();
        Ok(instance)
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn params(&self) -> Ms20FilterParams {
        self.params
    }

    pub fn telemetry(&self) -> Ms20Telemetry {
        self.telemetry
    }

    pub fn set_params(&mut self, params: Ms20FilterParams) -> Result<(), Ms20FilterError> {
        params.validate(self.sample_rate_hz)?;
        self.params = params;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), Ms20FilterError> {
        self.params.validate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.recompute_coefficients();
        self.reset();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.telemetry = Ms20Telemetry::default();
    }

    pub fn process_mono(&mut self, input: f64) -> Result<f64, Ms20FilterError> {
        if !input.is_finite() {
            return Err(Ms20FilterError::NonFiniteInput);
        }
        let (out, d_l) = self.left.process_sample(
            input,
            self.drive_lin,
            self.trim_lin,
            self.params.mix,
            self.params.mode,
            self.params.diode_model,
            self.g_main,
            self.k_main,
            self.g_hp,
            self.k_hp,
            self.params.oversampling,
        );
        self.update_telemetry(abs_f64(input), abs_f64(out), d_l);
        Ok(out)
    }

    pub fn process_stereo(
        &mut self,
        left_in: f64,
        right_in: f64,
    ) -> Result<(f64, f64), Ms20FilterError> {
        if !left_in.is_finite() || !right_in.is_finite() {
            return Err(Ms20FilterError::NonFiniteInput);
        }
        let (left_out, d_l) = self.left.process_sample(
            left_in,
            self.drive_lin,
            self.trim_lin,
            self.params.mix,
            self.params.mode,
            self.params.diode_model,
            self.g_main,
            self.k_main,
            self.g_hp,
            self.k_hp,
            self.params.oversampling,
        );
        let (right_out, d_r) = self.right.process_sample(
            right_in,
            self.drive_lin,
            self.trim_lin,
            self.params.mix,
            self.params.mode,
            self.params.diode_model,
            self.g_main,
            self.k_main,
            self.g_hp,
            self.k_hp,
            self.params.oversampling,
        );
        let in_peak = max_f64(abs_f64(left_in), abs_f64(right_in));
        let out_peak = max_f64(abs_f64(left_out), abs_f64(right_out));
        self.update_telemetry(in_peak, out_peak, max_f64(d_l, d_r));
        Ok((left_out, right_out))
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<usize, Ms20FilterError> {
        let len = if left.len() < right.len() {
            left.len()
        } else {
            right.len()
        };
        for idx in 0..len {
            let (l_out, r_out) = self.process_stereo(left[idx], right[idx])?;
            left[idx] = l_out;
            right[idx] = r_out;
        }
        Ok(len)
    }

    pub fn magnitude_response_db(&self, freq_hz: f64) -> Result<f64, Ms20FilterError> {
        if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > self.sample_rate_hz * 0.5 {
            return Err(Ms20FilterError::InvalidCutoffFrequency);
        }
        let mag = match self.params.mode {
            Ms20FilterMode::LowPass => {
                sallen_key_linear_mag(freq_hz, self.params.cutoff_hz, self.k_main, false)
            }
            Ms20FilterMode::HighPass => {
                sallen_key_linear_mag(freq_hz, self.params.cutoff_hz, self.k_main, true)
            }
            Ms20FilterMode::DualSerialHpLp => {
                let hp = sallen_key_linear_mag(freq_hz, self.params.hp_cutoff_hz, self.k_hp, true);
                let lp = sallen_key_linear_mag(freq_hz, self.params.cutoff_hz, self.k_main, false);
                hp * lp
            }
        };
        Ok(linear_to_db(mag))
    }

    fn recompute_coefficients(&mut self) {
        let os_rate = self.sample_rate_hz * (self.params.oversampling.factor() as f64);
        self.g_main = prewarp_tpt_gain(self.params.cutoff_hz, os_rate);
        self.g_hp = prewarp_tpt_gain(self.params.hp_cutoff_hz, os_rate);
        self.k_main = self.params.resonance * MAX_RESONANCE_FEEDBACK;
        self.k_hp = self.params.hp_resonance * MAX_RESONANCE_FEEDBACK;
        self.drive_lin = db_to_linear(self.params.drive_db);
        self.trim_lin = db_to_linear(self.params.output_trim_db);
        self.telemetry.is_self_oscillating = match self.params.mode {
            Ms20FilterMode::DualSerialHpLp => {
                self.params.resonance >= SELF_OSC_THRESHOLD
                    || self.params.hp_resonance >= SELF_OSC_THRESHOLD
            }
            Ms20FilterMode::LowPass | Ms20FilterMode::HighPass => {
                self.params.resonance >= SELF_OSC_THRESHOLD
            }
        };
    }

    fn update_telemetry(&mut self, in_peak: f64, out_peak: f64, diode_drive: f64) {
        if in_peak > self.telemetry.peak_in {
            self.telemetry.peak_in = in_peak;
        }
        if out_peak > self.telemetry.peak_out {
            self.telemetry.peak_out = out_peak;
        }
        if diode_drive > self.telemetry.max_diode_drive {
            self.telemetry.max_diode_drive = diode_drive;
        }
    }
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), Ms20FilterError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(Ms20FilterError::InvalidSampleRate);
    }
    Ok(())
}

fn prewarp_tpt_gain(cutoff_hz: f64, os_sample_rate_hz: f64) -> f64 {
    let clamped_fc = clamp_f64(
        cutoff_hz,
        MIN_CUTOFF_HZ,
        os_sample_rate_hz * MAX_CUTOFF_RATIO,
    );
    let g = tan_approx(PI * clamped_fc / os_sample_rate_hz);
    g / (1.0 + g)
}

fn diode_clip_with_deriv(x: f64, model: Ms20DiodeModel) -> (f64, f64) {
    let knee = match model {
        Ms20DiodeModel::SiliconAsymmetric => {
            if x >= 0.0 {
                0.72
            } else {
                1.05
            }
        }
        Ms20DiodeModel::SiliconSymmetric => 0.85,
        Ms20DiodeModel::GermaniumSoft => 0.48,
        Ms20DiodeModel::LedAggressive => 1.55,
    };
    let s = tanh_approx(x / knee);
    (knee * s, 1.0 - s * s)
}

fn sallen_key_linear_mag(freq_hz: f64, cutoff_hz: f64, k_feedback: f64, is_highpass: bool) -> f64 {
    let w = freq_hz / cutoff_hz;
    let w2 = w * w;
    let real = 1.0 - w2;
    let imag = (2.0 - k_feedback) * w;
    let denom = sqrt_f64(real * real + imag * imag);
    if denom < DB_EPSILON {
        return 1.0 / DB_EPSILON;
    }
    if is_highpass { w2 / denom } else { 1.0 / denom }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLUSH_LIMIT {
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

fn clamp_f64(x: f64, low: f64, high: f64) -> f64 {
    min_f64(max_f64(x, low), high)
}

fn sin_cos_quarter(x: f64) -> (f64, f64) {
    let x2 = x * x;
    let s = x
        * (1.0
            - x2 / 6.0
                * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0)))));
    let c = 1.0
        - x2 / 2.0 * (1.0 - x2 / 12.0 * (1.0 - x2 / 30.0 * (1.0 - x2 / 56.0 * (1.0 - x2 / 90.0))));
    (s, c)
}

fn tan_approx(x: f64) -> f64 {
    let clamped = clamp_f64(x, 0.0, 0.49 * PI);
    if clamped <= PI * 0.25 {
        let (s, c) = sin_cos_quarter(clamped);
        s / c
    } else {
        let (s, c) = sin_cos_quarter(HALF_PI - clamped);
        c / s
    }
}

fn exp_approx(x: f64) -> f64 {
    if x > 700.0 {
        return f64::MAX;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_float = x / LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i32
    } else {
        (k_float - 0.5) as i32
    };
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    for n in 1..=12 {
        term *= r / (n as f64);
        sum += term;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn tanh_approx(x: f64) -> f64 {
    if x >= 8.0 {
        return 1.0;
    }
    if x <= -8.0 {
        return -1.0;
    }
    let e2x = exp_approx(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn ln_approx(x: f64) -> f64 {
    if x <= 0.0 {
        return -1_000.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mant_bits = (bits & ((1_u64 << 52) - 1)) | (1023_u64 << 52);
    let m = f64::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut p = t;
    let mut sum = 0.0_f64;
    for n in 0..14 {
        sum += p / ((2 * n + 1) as f64);
        p *= t2;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let half_bits = (x.to_bits() >> 1) + (511_u64 << 52);
    let mut y = f64::from_bits(half_bits);
    for _ in 0..6 {
        y = 0.5 * (y + x / y);
    }
    y
}

fn db_to_linear(db: f64) -> f64 {
    exp_approx(db * (LN_10 / 20.0))
}

fn linear_to_db(lin: f64) -> f64 {
    20.0 * ln_approx(max_f64(lin, DB_EPSILON)) / LN_10
}

#[cfg(test)]
mod tests;
