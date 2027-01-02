#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CROSSOVER_HZ: f32 = 20.0;
const MAX_CROSSOVER_HZ: f32 = 500.0;
const MAX_NYQUIST_RATIO: f32 = 0.45;
const MIN_HIGH_WIDTH: f32 = 0.0;
const MAX_HIGH_WIDTH: f32 = 2.5;
const MIN_BAND_GAIN_DB: f32 = -12.0;
const MAX_BAND_GAIN_DB: f32 = 12.0;
const MIN_TRIM_DB: f32 = -18.0;
const MAX_TRIM_DB: f32 = 18.0;
const MIN_SMOOTHING_MS: f32 = 0.1;
const MAX_SMOOTHING_MS: f32 = 200.0;
const MIN_COMP_GAIN: f32 = 0.5;
const MAX_COMP_GAIN: f32 = 2.0;
const INV_SQRT_2: f64 = 0.707_106_781_186_547_6;
const PI_F64: f64 = core::f64::consts::PI;
const TWO_PI_F64: f64 = core::f64::consts::TAU;
const LN_2_F64: f64 = core::f64::consts::LN_2;
const LN_10_F64: f64 = core::f64::consts::LN_10;
const DENORMAL_GUARD: f32 = 1.0e-24;
const ENERGY_EPSILON: f32 = 1.0e-12;
const ENERGY_FOLLOWER_MS: f32 = 35.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShufflerError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidBassMonoAmount,
    InvalidHighWidth,
    InvalidLowMidGainDb,
    InvalidHighSideGainDb,
    InvalidShuffleAmount,
    InvalidSmoothingMs,
    InvalidTrimDb,
    InvalidBlockLength,
}

impl ShufflerError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 至 384000 Hz 范围内",
            Self::InvalidCrossoverFreq => {
                "低频单声道分频频率必须位于 20 至 500 Hz 范围内且低于奈奎斯特频率的 0.45 倍"
            }
            Self::InvalidBassMonoAmount => "低频单声道收束量必须位于 0.0 至 1.0 范围内",
            Self::InvalidHighWidth => "高频侧信号宽度系数必须位于 0.0 至 2.5 范围内",
            Self::InvalidLowMidGainDb => "低频中置补偿增益必须位于 -12.0 至 12.0 dB 范围内",
            Self::InvalidHighSideGainDb => "高频侧信号微调增益必须位于 -12.0 至 12.0 dB 范围内",
            Self::InvalidShuffleAmount => "低频相位洗牌量必须位于 -1.0 至 1.0 范围内",
            Self::InvalidSmoothingMs => "参数平滑时间必须位于 0.1 至 200.0 ms 范围内",
            Self::InvalidTrimDb => "输出微调增益必须位于 -18.0 至 18.0 dB 范围内",
            Self::InvalidBlockLength => "左右声道缓冲长度不一致",
        }
    }
}

impl fmt::Display for ShufflerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossoverSlope {
    Lr2,
    #[default]
    Lr4,
}

impl CrossoverSlope {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lr2 => "Linkwitz-Riley 12 dB/oct（二阶）",
            Self::Lr4 => "Linkwitz-Riley 24 dB/oct（四阶）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompensationMode {
    Off,
    #[default]
    EqualEnergy,
    ConstantMid,
}

impl CompensationMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭补偿",
            Self::EqualEnergy => "等能量补偿",
            Self::ConstantMid => "中置锚定补偿",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MonitorMode {
    #[default]
    Stereo,
    MidOnly,
    SideOnly,
    MonoFold,
}

impl MonitorMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo => "立体声",
            Self::MidOnly => "仅中置（M）",
            Self::SideOnly => "仅侧信号（S）",
            Self::MonoFold => "单声道折叠",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShufflerConfig {
    pub sample_rate_hz: f32,
    pub crossover_freq_hz: f32,
    pub slope: CrossoverSlope,
    pub bass_mono_amount: f32,
    pub high_width: f32,
    pub low_mid_gain_db: f32,
    pub high_side_gain_db: f32,
    pub shuffle_amount: f32,
    pub compensation_mode: CompensationMode,
    pub monitor_mode: MonitorMode,
    pub smoothing_ms: f32,
    pub output_trim_db: f32,
    pub bypass: bool,
}

impl Default for ShufflerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            crossover_freq_hz: 120.0,
            slope: CrossoverSlope::Lr4,
            bass_mono_amount: 1.0,
            high_width: 1.0,
            low_mid_gain_db: 0.0,
            high_side_gain_db: 0.0,
            shuffle_amount: 0.0,
            compensation_mode: CompensationMode::EqualEnergy,
            monitor_mode: MonitorMode::Stereo,
            smoothing_ms: 10.0,
            output_trim_db: 0.0,
            bypass: false,
        }
    }
}

impl ShufflerConfig {
    pub fn validate(&self) -> Result<(), ShufflerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ShufflerError::InvalidSampleRate);
        }
        let max_safe_freq = (self.sample_rate_hz * MAX_NYQUIST_RATIO).min(MAX_CROSSOVER_HZ);
        if !self.crossover_freq_hz.is_finite()
            || self.crossover_freq_hz < MIN_CROSSOVER_HZ
            || self.crossover_freq_hz > max_safe_freq
        {
            return Err(ShufflerError::InvalidCrossoverFreq);
        }
        if !self.bass_mono_amount.is_finite()
            || self.bass_mono_amount < 0.0
            || self.bass_mono_amount > 1.0
        {
            return Err(ShufflerError::InvalidBassMonoAmount);
        }
        if !self.high_width.is_finite()
            || self.high_width < MIN_HIGH_WIDTH
            || self.high_width > MAX_HIGH_WIDTH
        {
            return Err(ShufflerError::InvalidHighWidth);
        }
        if !self.low_mid_gain_db.is_finite()
            || self.low_mid_gain_db < MIN_BAND_GAIN_DB
            || self.low_mid_gain_db > MAX_BAND_GAIN_DB
        {
            return Err(ShufflerError::InvalidLowMidGainDb);
        }
        if !self.high_side_gain_db.is_finite()
            || self.high_side_gain_db < MIN_BAND_GAIN_DB
            || self.high_side_gain_db > MAX_BAND_GAIN_DB
        {
            return Err(ShufflerError::InvalidHighSideGainDb);
        }
        if !self.shuffle_amount.is_finite()
            || self.shuffle_amount < -1.0
            || self.shuffle_amount > 1.0
        {
            return Err(ShufflerError::InvalidShuffleAmount);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(ShufflerError::InvalidSmoothingMs);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(ShufflerError::InvalidTrimDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShufflerTelemetry {
    pub input_rms: f32,
    pub output_rms: f32,
    pub mid_rms: f32,
    pub side_rms: f32,
    pub low_side_rms: f32,
    pub high_side_rms: f32,
    pub correlation: f32,
    pub compensation_gain_linear: f32,
    pub compensation_gain_db: f32,
    pub frames_processed: u64,
}

fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_GUARD {
        0.0
    } else {
        x
    }
}

fn approx_sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(guess_bits);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn approx_sin_cos_f64(rad: f64) -> (f64, f64) {
    let mut x = rad;
    let k = (x / TWO_PI_F64 + 0.5) as i64;
    let mut kf = k as f64;
    if x < -0.5 * TWO_PI_F64 {
        kf = ((x / TWO_PI_F64) - 0.5) as i64 as f64;
    }
    x -= kf * TWO_PI_F64;
    let mut sign_cos = 1.0;
    if x > PI_F64 * 0.5 {
        x = PI_F64 - x;
        sign_cos = -1.0;
    } else if x < -PI_F64 * 0.5 {
        x = -PI_F64 - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let sin_val = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5_040.0
                        + x2 * (1.0 / 362_880.0 + x2 * (-1.0 / 39_916_800.0))))));
    let cos_val = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0
                    + x2 * (1.0 / 40_320.0
                        + x2 * (-1.0 / 3_628_800.0 + x2 * (1.0 / 479_001_600.0))))));
    (sin_val, cos_val * sign_cos)
}

fn approx_tan_f64(rad: f64) -> f64 {
    let (s, c) = approx_sin_cos_f64(rad);
    if c.abs() < 1.0e-12 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

fn approx_exp_f64(x: f64) -> f64 {
    let clamped = x.clamp(-80.0, 80.0);
    let n_f = clamped / LN_2_F64;
    let n = if n_f >= 0.0 {
        (n_f + 0.5) as i32
    } else {
        (n_f - 0.5) as i32
    };
    let r = clamped - (n as f64) * LN_2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1;
    while k <= 12 {
        term *= r / (k as f64);
        sum += term;
        k += 1;
    }
    let exp_n = f64::from_bits(((n + 1023) as u64) << 52);
    sum * exp_n
}

fn approx_ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -80.0;
    }
    let bits = x.to_bits();
    let exp_bits = ((bits >> 52) & 0x7ff) as i32;
    let exp_unbiased = exp_bits - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp_unbiased;
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow_t = t;
    let mut sum = t;
    let mut k = 1;
    while k <= 10 {
        pow_t *= t2;
        sum += pow_t / ((2 * k + 1) as f64);
        k += 1;
    }
    2.0 * sum + (e as f64) * LN_2_F64
}

fn db_to_lin(db: f32) -> f32 {
    approx_exp_f64((db as f64) * (LN_10_F64 / 20.0)) as f32
}

fn lin_to_db(lin: f32) -> f32 {
    let safe = if lin < 1.0e-6 { 1.0e-6 } else { lin };
    (20.0 * approx_ln_f64(safe as f64) / LN_10_F64) as f32
}

fn smooth_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let tau_samples = (time_ms * 0.001 * sample_rate_hz).max(1.0);
    (1.0 - approx_exp_f64(-1.0 / (tau_samples as f64))) as f32
}

#[derive(Debug, Clone, Copy, Default)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_first_order_lowpass(&mut self, freq_hz: f64, sample_rate_hz: f64) {
        let k = approx_tan_f64(PI_F64 * freq_hz / sample_rate_hz);
        let norm = 1.0 / (1.0 + k);
        self.b0 = k * norm;
        self.b1 = self.b0;
        self.b2 = 0.0;
        self.a1 = (k - 1.0) * norm;
        self.a2 = 0.0;
    }

    fn set_first_order_highpass(&mut self, freq_hz: f64, sample_rate_hz: f64) {
        let k = approx_tan_f64(PI_F64 * freq_hz / sample_rate_hz);
        let norm = 1.0 / (1.0 + k);
        self.b0 = norm;
        self.b1 = -norm;
        self.b2 = 0.0;
        self.a1 = (k - 1.0) * norm;
        self.a2 = 0.0;
    }

    fn set_butterworth_lowpass(&mut self, freq_hz: f64, sample_rate_hz: f64) {
        let k = approx_tan_f64(PI_F64 * freq_hz / sample_rate_hz);
        let k2 = k * k;
        let sqrt2_k = (2.0 * INV_SQRT_2) * k;
        let norm = 1.0 / (1.0 + sqrt2_k + k2);
        self.b0 = k2 * norm;
        self.b1 = 2.0 * self.b0;
        self.b2 = self.b0;
        self.a1 = 2.0 * (k2 - 1.0) * norm;
        self.a2 = (1.0 - sqrt2_k + k2) * norm;
    }

    fn set_butterworth_highpass(&mut self, freq_hz: f64, sample_rate_hz: f64) {
        let k = approx_tan_f64(PI_F64 * freq_hz / sample_rate_hz);
        let k2 = k * k;
        let sqrt2_k = (2.0 * INV_SQRT_2) * k;
        let norm = 1.0 / (1.0 + sqrt2_k + k2);
        self.b0 = norm;
        self.b1 = -2.0 * norm;
        self.b2 = norm;
        self.a1 = 2.0 * (k2 - 1.0) * norm;
        self.a2 = (1.0 - sqrt2_k + k2) * norm;
    }

    fn set_allpass_first_order(&mut self, freq_hz: f64, sample_rate_hz: f64) {
        let k = approx_tan_f64(PI_F64 * freq_hz / sample_rate_hz);
        let a = (k - 1.0) / (k + 1.0);
        self.b0 = a;
        self.b1 = 1.0;
        self.b2 = 0.0;
        self.a1 = a;
        self.a2 = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        let next_z1 = self.b1 * x - self.a1 * y + self.z2;
        let next_z2 = self.b2 * x - self.a2 * y;
        self.z1 = if next_z1.abs() < 1.0e-30 {
            0.0
        } else {
            next_z1
        };
        self.z2 = if next_z2.abs() < 1.0e-30 {
            0.0
        } else {
            next_z2
        };
        y
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct LinkwitzRileySplitter {
    lp1: Biquad,
    lp2: Biquad,
    hp1: Biquad,
    hp2: Biquad,
    slope: CrossoverSlope,
}

impl LinkwitzRileySplitter {
    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    fn configure(&mut self, freq_hz: f32, sample_rate_hz: f32, slope: CrossoverSlope) {
        self.slope = slope;
        let f = freq_hz as f64;
        let sr = sample_rate_hz as f64;
        match slope {
            CrossoverSlope::Lr2 => {
                self.lp1.set_first_order_lowpass(f, sr);
                self.lp2.set_first_order_lowpass(f, sr);
                self.hp1.set_first_order_highpass(f, sr);
                self.hp2.set_first_order_highpass(f, sr);
            }
            CrossoverSlope::Lr4 => {
                self.lp1.set_butterworth_lowpass(f, sr);
                self.lp2.set_butterworth_lowpass(f, sr);
                self.hp1.set_butterworth_highpass(f, sr);
                self.hp2.set_butterworth_highpass(f, sr);
            }
        }
    }

    fn process(&mut self, x: f32) -> (f32, f32) {
        let xd = x as f64;
        let low = self.lp2.process(self.lp1.process(xd));
        let high_raw = self.hp2.process(self.hp1.process(xd));
        let high = match self.slope {
            CrossoverSlope::Lr2 => -high_raw,
            CrossoverSlope::Lr4 => high_raw,
        };
        (low as f32, high as f32)
    }
}

#[derive(Debug, Clone, Copy)]
struct ParamSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl ParamSmoother {
    fn new(initial: f32, time_ms: f32, sample_rate_hz: f32) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: smooth_coeff(time_ms, sample_rate_hz),
        }
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn set_time(&mut self, time_ms: f32, sample_rate_hz: f32) {
        self.coeff = smooth_coeff(time_ms, sample_rate_hz);
    }

    fn snap(&mut self, value: f32) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f32 {
        self.current += self.coeff * (self.target - self.current);
        if (self.target - self.current).abs() < 1.0e-7 {
            self.current = self.target;
        }
        self.current
    }
}

#[derive(Debug, Clone)]
pub struct MidSideShufflerBassMonoDsp {
    config: ShufflerConfig,
    mid_splitter: LinkwitzRileySplitter,
    side_splitter: LinkwitzRileySplitter,
    shuffle_allpass: Biquad,
    bass_mono_smoother: ParamSmoother,
    high_width_smoother: ParamSmoother,
    low_mid_gain_smoother: ParamSmoother,
    high_side_gain_smoother: ParamSmoother,
    shuffle_smoother: ParamSmoother,
    trim_gain_smoother: ParamSmoother,
    comp_gain_smoother: ParamSmoother,
    energy_coeff: f32,
    in_energy_sq: f32,
    out_energy_sq: f32,
    mid_energy_sq: f32,
    side_energy_sq: f32,
    low_side_energy_sq: f32,
    high_side_energy_sq: f32,
    corr_left_sq: f32,
    corr_right_sq: f32,
    corr_lr: f32,
    frames_processed: u64,
}

impl MidSideShufflerBassMonoDsp {
    pub fn new(config: ShufflerConfig) -> Result<Self, ShufflerError> {
        config.validate()?;
        let mut mid_splitter = LinkwitzRileySplitter::default();
        let mut side_splitter = LinkwitzRileySplitter::default();
        mid_splitter.configure(
            config.crossover_freq_hz,
            config.sample_rate_hz,
            config.slope,
        );
        side_splitter.configure(
            config.crossover_freq_hz,
            config.sample_rate_hz,
            config.slope,
        );

        let mut shuffle_allpass = Biquad::default();
        shuffle_allpass.set_allpass_first_order(
            config.crossover_freq_hz as f64,
            config.sample_rate_hz as f64,
        );

        let low_mid_lin = db_to_lin(config.low_mid_gain_db);
        let high_side_lin = db_to_lin(config.high_side_gain_db);
        let trim_lin = db_to_lin(config.output_trim_db);

        Ok(Self {
            config,
            mid_splitter,
            side_splitter,
            shuffle_allpass,
            bass_mono_smoother: ParamSmoother::new(
                config.bass_mono_amount,
                config.smoothing_ms,
                config.sample_rate_hz,
            ),
            high_width_smoother: ParamSmoother::new(
                config.high_width,
                config.smoothing_ms,
                config.sample_rate_hz,
            ),
            low_mid_gain_smoother: ParamSmoother::new(
                low_mid_lin,
                config.smoothing_ms,
                config.sample_rate_hz,
            ),
            high_side_gain_smoother: ParamSmoother::new(
                high_side_lin,
                config.smoothing_ms,
                config.sample_rate_hz,
            ),
            shuffle_smoother: ParamSmoother::new(
                config.shuffle_amount,
                config.smoothing_ms,
                config.sample_rate_hz,
            ),
            trim_gain_smoother: ParamSmoother::new(
                trim_lin,
                config.smoothing_ms,
                config.sample_rate_hz,
            ),
            comp_gain_smoother: ParamSmoother::new(1.0, ENERGY_FOLLOWER_MS, config.sample_rate_hz),
            energy_coeff: smooth_coeff(ENERGY_FOLLOWER_MS, config.sample_rate_hz),
            in_energy_sq: 0.0,
            out_energy_sq: 0.0,
            mid_energy_sq: 0.0,
            side_energy_sq: 0.0,
            low_side_energy_sq: 0.0,
            high_side_energy_sq: 0.0,
            corr_left_sq: 0.0,
            corr_right_sq: 0.0,
            corr_lr: 0.0,
            frames_processed: 0,
        })
    }

    pub fn config(&self) -> ShufflerConfig {
        self.config
    }

    pub fn set_config(&mut self, config: ShufflerConfig) -> Result<(), ShufflerError> {
        config.validate()?;
        let sr_changed = (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1.0e-3;
        let xover_changed = (config.crossover_freq_hz - self.config.crossover_freq_hz).abs()
            > 1.0e-3
            || config.slope != self.config.slope
            || sr_changed;

        self.config = config;

        if xover_changed {
            self.mid_splitter.configure(
                config.crossover_freq_hz,
                config.sample_rate_hz,
                config.slope,
            );
            self.side_splitter.configure(
                config.crossover_freq_hz,
                config.sample_rate_hz,
                config.slope,
            );
            self.shuffle_allpass.set_allpass_first_order(
                config.crossover_freq_hz as f64,
                config.sample_rate_hz as f64,
            );
        }

        self.bass_mono_smoother
            .set_time(config.smoothing_ms, config.sample_rate_hz);
        self.high_width_smoother
            .set_time(config.smoothing_ms, config.sample_rate_hz);
        self.low_mid_gain_smoother
            .set_time(config.smoothing_ms, config.sample_rate_hz);
        self.high_side_gain_smoother
            .set_time(config.smoothing_ms, config.sample_rate_hz);
        self.shuffle_smoother
            .set_time(config.smoothing_ms, config.sample_rate_hz);
        self.trim_gain_smoother
            .set_time(config.smoothing_ms, config.sample_rate_hz);
        self.comp_gain_smoother
            .set_time(ENERGY_FOLLOWER_MS, config.sample_rate_hz);
        self.energy_coeff = smooth_coeff(ENERGY_FOLLOWER_MS, config.sample_rate_hz);

        self.bass_mono_smoother.set_target(config.bass_mono_amount);
        self.high_width_smoother.set_target(config.high_width);
        self.low_mid_gain_smoother
            .set_target(db_to_lin(config.low_mid_gain_db));
        self.high_side_gain_smoother
            .set_target(db_to_lin(config.high_side_gain_db));
        self.shuffle_smoother.set_target(config.shuffle_amount);
        self.trim_gain_smoother
            .set_target(db_to_lin(config.output_trim_db));

        Ok(())
    }

    pub fn reset(&mut self) {
        self.mid_splitter.reset();
        self.side_splitter.reset();
        self.shuffle_allpass.reset();
        self.bass_mono_smoother.snap(self.config.bass_mono_amount);
        self.high_width_smoother.snap(self.config.high_width);
        self.low_mid_gain_smoother
            .snap(db_to_lin(self.config.low_mid_gain_db));
        self.high_side_gain_smoother
            .snap(db_to_lin(self.config.high_side_gain_db));
        self.shuffle_smoother.snap(self.config.shuffle_amount);
        self.trim_gain_smoother
            .snap(db_to_lin(self.config.output_trim_db));
        self.comp_gain_smoother.snap(1.0);
        self.in_energy_sq = 0.0;
        self.out_energy_sq = 0.0;
        self.mid_energy_sq = 0.0;
        self.side_energy_sq = 0.0;
        self.low_side_energy_sq = 0.0;
        self.high_side_energy_sq = 0.0;
        self.corr_left_sq = 0.0;
        self.corr_right_sq = 0.0;
        self.corr_lr = 0.0;
        self.frames_processed = 0;
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let in_pwr = 0.5 * (in_l * in_l + in_r * in_r);

        if self.config.bypass {
            self.update_input_telemetry(in_pwr);
            self.update_output_telemetry(
                in_l,
                in_r,
                0.5 * (in_l + in_r),
                0.5 * (in_l - in_r),
                0.0,
                0.0,
            );
            self.comp_gain_smoother.set_target(1.0);
            let _ = self.comp_gain_smoother.next();
            self.frames_processed = self.frames_processed.wrapping_add(1);
            return (in_l, in_r);
        }

        let mid_in = 0.5 * (in_l + in_r);
        let side_in = 0.5 * (in_l - in_r);

        let (mid_low_raw, mid_high) = self.mid_splitter.process(mid_in);
        let (side_low_raw, side_high_raw) = self.side_splitter.process(side_in);

        let bass_mono = self.bass_mono_smoother.next();
        let high_width = self.high_width_smoother.next();
        let low_mid_gain = self.low_mid_gain_smoother.next();
        let high_side_gain = self.high_side_gain_smoother.next();
        let shuffle = self.shuffle_smoother.next();
        let trim_gain = self.trim_gain_smoother.next();

        let side_low_shifted = self.shuffle_allpass.process(side_low_raw as f64) as f32;
        let side_low_shuffled = side_low_raw + shuffle * (side_low_shifted - side_low_raw);

        let low_side_keep = 1.0 - bass_mono;
        let side_low_out = side_low_shuffled * low_side_keep;

        let mid_low_out = mid_low_raw * low_mid_gain;

        let effective_high_side_gain = high_width * high_side_gain;
        let side_high_out = side_high_raw * effective_high_side_gain;

        let raw_mid_out = mid_low_out + mid_high;
        let raw_side_out = side_low_out + side_high_out;

        let pre_comp_pwr = raw_mid_out * raw_mid_out + raw_side_out * raw_side_out;
        let target_comp = match self.config.compensation_mode {
            CompensationMode::Off => 1.0,
            CompensationMode::EqualEnergy => {
                let in_ms_pwr = mid_in * mid_in + side_in * side_in;
                if in_ms_pwr < ENERGY_EPSILON && pre_comp_pwr < ENERGY_EPSILON {
                    1.0
                } else {
                    let ratio = (self.in_energy_sq + in_ms_pwr + ENERGY_EPSILON)
                        / (self.out_energy_sq * 2.0 + pre_comp_pwr + ENERGY_EPSILON);
                    (approx_sqrt_f64(ratio as f64) as f32).clamp(MIN_COMP_GAIN, MAX_COMP_GAIN)
                }
            }
            CompensationMode::ConstantMid => {
                let width_delta = effective_high_side_gain * effective_high_side_gain - 1.0;
                if width_delta <= 0.0 {
                    1.0
                } else {
                    let denom = 1.0 + 0.15 * width_delta;
                    (approx_sqrt_f64(1.0 / (denom as f64)) as f32).clamp(MIN_COMP_GAIN, 1.0)
                }
            }
        };

        self.comp_gain_smoother.set_target(target_comp);
        let comp_gain = self.comp_gain_smoother.next();
        let total_gain = comp_gain * trim_gain;

        let mid_out = sanitize_sample(raw_mid_out * total_gain);
        let side_out = sanitize_sample(raw_side_out * total_gain);

        let (out_l, out_r) = match self.config.monitor_mode {
            MonitorMode::Stereo => (mid_out + side_out, mid_out - side_out),
            MonitorMode::MidOnly => (mid_out, mid_out),
            MonitorMode::SideOnly => (side_out, -side_out),
            MonitorMode::MonoFold => (mid_out, mid_out),
        };

        let out_l = sanitize_sample(out_l);
        let out_r = sanitize_sample(out_r);

        self.update_input_telemetry(in_pwr);
        self.update_output_telemetry(
            out_l,
            out_r,
            mid_out,
            side_out,
            side_low_out * total_gain,
            side_high_out * total_gain,
        );
        self.frames_processed = self.frames_processed.wrapping_add(1);

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ShufflerError> {
        if left.len() != right.len() {
            return Err(ShufflerError::InvalidBlockLength);
        }
        let len = left.len();
        let mut i = 0;
        while i < len {
            let (out_l, out_r) = self.process_frame(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> ShufflerTelemetry {
        let corr_denom = approx_sqrt_f64((self.corr_left_sq * self.corr_right_sq) as f64) as f32;
        let correlation = if corr_denom > ENERGY_EPSILON {
            (self.corr_lr / corr_denom).clamp(-1.0, 1.0)
        } else {
            1.0
        };
        let comp_lin = self.comp_gain_smoother.current;
        ShufflerTelemetry {
            input_rms: approx_sqrt_f64(self.in_energy_sq as f64) as f32,
            output_rms: approx_sqrt_f64(self.out_energy_sq as f64) as f32,
            mid_rms: approx_sqrt_f64(self.mid_energy_sq as f64) as f32,
            side_rms: approx_sqrt_f64(self.side_energy_sq as f64) as f32,
            low_side_rms: approx_sqrt_f64(self.low_side_energy_sq as f64) as f32,
            high_side_rms: approx_sqrt_f64(self.high_side_energy_sq as f64) as f32,
            correlation,
            compensation_gain_linear: comp_lin,
            compensation_gain_db: lin_to_db(comp_lin),
            frames_processed: self.frames_processed,
        }
    }

    fn update_input_telemetry(&mut self, in_pwr: f32) {
        self.in_energy_sq += self.energy_coeff * (in_pwr - self.in_energy_sq);
    }

    fn update_output_telemetry(
        &mut self,
        out_l: f32,
        out_r: f32,
        mid_out: f32,
        side_out: f32,
        low_side_out: f32,
        high_side_out: f32,
    ) {
        let c = self.energy_coeff;
        let out_pwr = 0.5 * (out_l * out_l + out_r * out_r);
        self.out_energy_sq += c * (out_pwr - self.out_energy_sq);
        self.mid_energy_sq += c * (mid_out * mid_out - self.mid_energy_sq);
        self.side_energy_sq += c * (side_out * side_out - self.side_energy_sq);
        self.low_side_energy_sq += c * (low_side_out * low_side_out - self.low_side_energy_sq);
        self.high_side_energy_sq += c * (high_side_out * high_side_out - self.high_side_energy_sq);
        self.corr_left_sq += c * (out_l * out_l - self.corr_left_sq);
        self.corr_right_sq += c * (out_r * out_r - self.corr_right_sq);
        self.corr_lr += c * (out_l * out_r - self.corr_lr);
    }
}

#[cfg(test)]
mod tests;
