use core::error::Error;
use core::f64::consts::LN_2;
use core::f64::consts::PI;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_THRESHOLD_DB: f64 = -36.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 24.0;
const MIN_OUTPUT_GAIN_DB: f64 = -24.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const MIN_CEILING_DB: f64 = -24.0;
const MAX_CEILING_DB: f64 = 0.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-18;
const LN_10: f64 = 2.302_585_092_994_046;
const DB_TO_LN_FACTOR: f64 = LN_10 / 20.0;
const LN_TO_DB_FACTOR: f64 = 20.0 / LN_10;
const TWO_PI: f64 = PI * 2.0;
const HALF_PI: f64 = PI * 0.5;
const SQRT_TWO: f64 = 1.414_213_562_373_095_1;
const MIN_LINEAR_LEVEL: f64 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaximizerError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidDriveDb,
    InvalidThresholdDb,
    InvalidKneeDb,
    InvalidOutputGainDb,
    InvalidCeilingDb,
    InvalidMix,
    InvalidCoherenceThreshold,
    BufferLengthMismatch,
}

impl MaximizerError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且在 8000 至 384000 Hz 范围内",
            Self::InvalidCrossoverFreq => {
                "分频点频率必须为有限值、满足低中频分频点小于中高频分频点且低于奈奎斯特频率的 45%"
            }
            Self::InvalidDriveDb => "频段驱动增益必须为有限值且在 -24.0 至 36.0 dB 范围内",
            Self::InvalidThresholdDb => "削波阈值必须为有限值且在 -36.0 至 0.0 dB 范围内",
            Self::InvalidKneeDb => "软膝宽度必须为有限值且在 0.0 至 24.0 dB 范围内",
            Self::InvalidOutputGainDb => "频段输出补偿增益必须为有限值且在 -24.0 至 24.0 dB 范围内",
            Self::InvalidCeilingDb => "输出天花板电平必须为有限值且在 -24.0 至 0.0 dB 范围内",
            Self::InvalidMix => "干湿混合比例必须为有限值且在 0.0 至 1.0 范围内",
            Self::InvalidCoherenceThreshold => {
                "相位一致性阈值必须为有限值且在 0.0 至 1.0 范围内且告警阈值不低于异常阈值"
            }
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for MaximizerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for MaximizerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoftClipCurve {
    TanhSoft,
    CubicSoft,
    ArctanSoft,
    HardKnee,
}

impl SoftClipCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TanhSoft => "双曲正切软削波",
            Self::CubicSoft => "三次多项式软削波",
            Self::ArctanSoft => "反正切暖感削波",
            Self::HardKnee => "硬膝限幅削波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandId {
    Low = 0,
    Mid = 1,
    High = 2,
}

impl BandId {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Low => "低频段",
            Self::Mid => "中频段",
            Self::High => "高频段",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseCoherenceStatus {
    Coherent,
    Warning,
    Divergent,
}

impl PhaseCoherenceStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Coherent => "相位一致",
            Self::Warning => "相位偏移警告",
            Self::Divergent => "相位异常",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandConfig {
    pub drive_db: f64,
    pub threshold_db: f64,
    pub knee_db: f64,
    pub output_gain_db: f64,
    pub curve: SoftClipCurve,
    pub bypass: bool,
}

impl Default for BandConfig {
    fn default() -> Self {
        Self {
            drive_db: 0.0,
            threshold_db: -1.0,
            knee_db: 6.0,
            output_gain_db: 0.0,
            curve: SoftClipCurve::TanhSoft,
            bypass: false,
        }
    }
}

impl BandConfig {
    pub fn validate(&self) -> Result<(), MaximizerError> {
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(MaximizerError::InvalidDriveDb);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(MaximizerError::InvalidThresholdDb);
        }
        if !self.knee_db.is_finite() || self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB {
            return Err(MaximizerError::InvalidKneeDb);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(MaximizerError::InvalidOutputGainDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultibandMaximizerConfig {
    pub sample_rate_hz: f64,
    pub low_mid_hz: f64,
    pub mid_high_hz: f64,
    pub low_band: BandConfig,
    pub mid_band: BandConfig,
    pub high_band: BandConfig,
    pub ceiling_db: f64,
    pub mix: f64,
    pub coherence_warn_threshold: f64,
    pub coherence_fail_threshold: f64,
    pub bypass: bool,
}

impl Default for MultibandMaximizerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            low_mid_hz: 200.0,
            mid_high_hz: 3_200.0,
            low_band: BandConfig::default(),
            mid_band: BandConfig::default(),
            high_band: BandConfig::default(),
            ceiling_db: -0.3,
            mix: 1.0,
            coherence_warn_threshold: 0.5,
            coherence_fail_threshold: 0.0,
            bypass: false,
        }
    }
}

impl MultibandMaximizerConfig {
    pub fn validate(&self) -> Result<(), MaximizerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(MaximizerError::InvalidSampleRate);
        }
        let max_crossover = self.sample_rate_hz * 0.45;
        if !self.low_mid_hz.is_finite()
            || !self.mid_high_hz.is_finite()
            || self.low_mid_hz <= 20.0
            || self.mid_high_hz <= self.low_mid_hz
            || self.mid_high_hz >= max_crossover
        {
            return Err(MaximizerError::InvalidCrossoverFreq);
        }
        self.low_band.validate()?;
        self.mid_band.validate()?;
        self.high_band.validate()?;
        if !self.ceiling_db.is_finite()
            || self.ceiling_db < MIN_CEILING_DB
            || self.ceiling_db > MAX_CEILING_DB
        {
            return Err(MaximizerError::InvalidCeilingDb);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(MaximizerError::InvalidMix);
        }
        if !self.coherence_warn_threshold.is_finite()
            || !self.coherence_fail_threshold.is_finite()
            || self.coherence_fail_threshold < 0.0
            || self.coherence_warn_threshold > 1.0
            || self.coherence_warn_threshold < self.coherence_fail_threshold
        {
            return Err(MaximizerError::InvalidCoherenceThreshold);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BandTelemetry {
    pub peak_in: f64,
    pub peak_out: f64,
    pub max_gr_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaximizerTelemetry {
    pub bands: [BandTelemetry; 3],
    pub output_peak: f64,
    pub limiter_max_gr_db: f64,
    pub stereo_correlation: f64,
    pub phase_coherence: f64,
    pub coherence_status: PhaseCoherenceStatus,
    pub denormal_flushed_count: u64,
    pub processed_frames: u64,
}

impl Default for MaximizerTelemetry {
    fn default() -> Self {
        Self {
            bands: [BandTelemetry::default(); 3],
            output_peak: 0.0,
            limiter_max_gr_db: 0.0,
            stereo_correlation: 1.0,
            phase_coherence: 1.0,
            coherence_status: PhaseCoherenceStatus::Coherent,
            denormal_flushed_count: 0,
            processed_frames: 0,
        }
    }
}

#[inline]
fn sanitize_sample(x: f64) -> (f64, bool) {
    if !x.is_finite() {
        (0.0, true)
    } else if x != 0.0 && x.abs() < DENORMAL_THRESHOLD {
        (0.0, true)
    } else {
        (x, false)
    }
}

#[inline]
fn sanitize_value(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn wrap_pi(mut x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let turns = (x / TWO_PI + 0.5) as i64;
    x -= (turns as f64) * TWO_PI;
    if x > PI {
        x -= TWO_PI;
    } else if x < -PI {
        x += TWO_PI;
    }
    x
}

fn sin_approx(x: f64) -> f64 {
    let mut r = wrap_pi(x);
    if r > HALF_PI {
        r = PI - r;
    } else if r < -HALF_PI {
        r = -PI - r;
    }
    let x2 = r * r;
    let c7 = -1.0 / 5040.0;
    let c5 = 1.0 / 120.0;
    let c3 = -1.0 / 6.0;
    r * (1.0 + x2 * (c3 + x2 * (c5 + x2 * (c7 + x2 * (1.0 / 362_880.0)))))
}

fn cos_approx(x: f64) -> f64 {
    sin_approx(x + HALF_PI)
}

fn tan_approx(x: f64) -> f64 {
    let c = cos_approx(x);
    let safe_c = if c.abs() < 1.0e-9 {
        if c >= 0.0 { 1.0e-9 } else { -1.0e-9 }
    } else {
        c
    };
    sin_approx(x) / safe_c
}

fn sqrt_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let half_exp = (((bits >> 52) as i64 - 1023) >> 1) + 1023;
    let mut y = f64::from_bits(((half_exp as u64) << 52) | ((bits & 0x000f_ffff_ffff_ffff) >> 1));
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn exp_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() { f64::MAX } else { 0.0 };
    }
    let clamped = x.clamp(-80.0, 80.0);
    let k_float = (clamped / LN_2) + if clamped >= 0.0 { 0.5 } else { -0.5 };
    let k = k_float as i32;
    let r = clamped - (k as f64) * LN_2;
    let p = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0 + r * (1.0 / 720.0 + r * (1.0 / 5040.0)))))));
    let exp_bits = ((k + 1023).clamp(1, 2046) as u64) << 52;
    p * f64::from_bits(exp_bits)
}

fn ln_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -100.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) as i32) - 1023;
    let mant = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52));
    let t = (mant - 1.0) / (mant + 1.0);
    let t2 = t * t;
    let poly = t
        * (1.0
            + t2 * (1.0 / 3.0
                + t2 * (1.0 / 5.0 + t2 * (1.0 / 7.0 + t2 * (1.0 / 9.0 + t2 * (1.0 / 11.0))))));
    2.0 * poly + (exp as f64) * LN_2
}

pub fn db_to_linear(db: f64) -> f64 {
    exp_approx(db * DB_TO_LN_FACTOR)
}

pub fn linear_to_db(linear: f64) -> f64 {
    let clamped = if linear.is_finite() && linear > MIN_LINEAR_LEVEL {
        linear
    } else {
        MIN_LINEAR_LEVEL
    };
    ln_approx(clamped) * LN_TO_DB_FACTOR
}

fn tanh_approx(x: f64) -> f64 {
    if x > 10.0 {
        return 1.0;
    }
    if x < -10.0 {
        return -1.0;
    }
    let e2 = exp_approx(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

fn atan_core(x: f64) -> f64 {
    let x2 = x * x;
    x / (1.0 + 0.28125 * x2)
}

fn atan_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() {
            HALF_PI
        } else {
            -HALF_PI
        };
    }
    let ax = x.abs();
    let val = if ax <= 1.0 {
        atan_core(ax)
    } else {
        HALF_PI - atan_core(1.0 / ax)
    };
    if x >= 0.0 { val } else { -val }
}

pub fn eval_soft_clip(sample: f64, threshold_lin: f64, knee_db: f64, curve: SoftClipCurve) -> f64 {
    let x = sanitize_value(sample);
    if x == 0.0 {
        return 0.0;
    }
    let sign = if x >= 0.0 { 1.0 } else { -1.0 };
    let ax = x.abs();
    let thr = threshold_lin.max(MIN_LINEAR_LEVEL);
    let knee_factor = if knee_db > 0.0 {
        db_to_linear(-knee_db).clamp(0.05, 1.0)
    } else {
        1.0
    };
    let knee_start = thr * knee_factor;
    if ax <= knee_start {
        return x;
    }
    let headroom = thr - knee_start;
    if headroom <= MIN_LINEAR_LEVEL {
        return sanitize_value(sign * thr);
    }
    let u = (ax - knee_start) / headroom;
    let shaped_norm = match curve {
        SoftClipCurve::TanhSoft => tanh_approx(u),
        SoftClipCurve::CubicSoft => {
            if u >= 1.5 {
                1.0
            } else {
                u - (4.0 / 27.0) * u * u * u
            }
        }
        SoftClipCurve::ArctanSoft => atan_approx(u * HALF_PI) / HALF_PI,
        SoftClipCurve::HardKnee => u.min(1.0),
    };
    let limited = (knee_start + headroom * shaped_norm).min(thr);
    sanitize_value(sign * limited)
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn lowpass(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let omega = PI * (freq_hz / sample_rate_hz).clamp(0.0001, 0.48);
        let k = tan_approx(omega);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT_TWO * k + k2);
        Self {
            b0: k2 * norm,
            b1: 2.0 * k2 * norm,
            b2: k2 * norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - SQRT_TWO * k + k2) * norm,
        }
    }

    fn highpass(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let omega = PI * (freq_hz / sample_rate_hz).clamp(0.0001, 0.48);
        let k = tan_approx(omega);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT_TWO * k + k2);
        Self {
            b0: norm,
            b1: -2.0 * norm,
            b2: norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - SQRT_TWO * k + k2) * norm,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn tick(&mut self, c: BiquadCoeffs, input: f64) -> f64 {
        let x = sanitize_value(input);
        let y = sanitize_value(c.b0 * x + self.z1);
        self.z1 = sanitize_value(c.b1 * x - c.a1 * y + self.z2);
        self.z2 = sanitize_value(c.b2 * x - c.a2 * y);
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4Filter {
    coeffs: BiquadCoeffs,
    s1: BiquadState,
    s2: BiquadState,
}

impl Lr4Filter {
    fn lowpass(sample_rate_hz: f64, freq_hz: f64) -> Self {
        Self {
            coeffs: BiquadCoeffs::lowpass(sample_rate_hz, freq_hz),
            s1: BiquadState::default(),
            s2: BiquadState::default(),
        }
    }

    fn highpass(sample_rate_hz: f64, freq_hz: f64) -> Self {
        Self {
            coeffs: BiquadCoeffs::highpass(sample_rate_hz, freq_hz),
            s1: BiquadState::default(),
            s2: BiquadState::default(),
        }
    }

    fn set_lowpass(&mut self, sample_rate_hz: f64, freq_hz: f64) {
        self.coeffs = BiquadCoeffs::lowpass(sample_rate_hz, freq_hz);
    }

    fn set_highpass(&mut self, sample_rate_hz: f64, freq_hz: f64) {
        self.coeffs = BiquadCoeffs::highpass(sample_rate_hz, freq_hz);
    }

    fn reset(&mut self) {
        self.s1.reset();
        self.s2.reset();
    }

    fn tick(&mut self, x: f64) -> f64 {
        let mid = self.s1.tick(self.coeffs, x);
        self.s2.tick(self.coeffs, mid)
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4Crossover3Band {
    lp_low_mid: Lr4Filter,
    hp_low_mid: Lr4Filter,
    lp_mid_high: Lr4Filter,
    hp_mid_high: Lr4Filter,
    ap_low_lp: Lr4Filter,
    ap_low_hp: Lr4Filter,
}

impl Lr4Crossover3Band {
    fn new(sample_rate_hz: f64, low_mid_hz: f64, mid_high_hz: f64) -> Self {
        Self {
            lp_low_mid: Lr4Filter::lowpass(sample_rate_hz, low_mid_hz),
            hp_low_mid: Lr4Filter::highpass(sample_rate_hz, low_mid_hz),
            lp_mid_high: Lr4Filter::lowpass(sample_rate_hz, mid_high_hz),
            hp_mid_high: Lr4Filter::highpass(sample_rate_hz, mid_high_hz),
            ap_low_lp: Lr4Filter::lowpass(sample_rate_hz, mid_high_hz),
            ap_low_hp: Lr4Filter::highpass(sample_rate_hz, mid_high_hz),
        }
    }

    fn update(&mut self, sample_rate_hz: f64, low_mid_hz: f64, mid_high_hz: f64) {
        self.lp_low_mid.set_lowpass(sample_rate_hz, low_mid_hz);
        self.hp_low_mid.set_highpass(sample_rate_hz, low_mid_hz);
        self.lp_mid_high.set_lowpass(sample_rate_hz, mid_high_hz);
        self.hp_mid_high.set_highpass(sample_rate_hz, mid_high_hz);
        self.ap_low_lp.set_lowpass(sample_rate_hz, mid_high_hz);
        self.ap_low_hp.set_highpass(sample_rate_hz, mid_high_hz);
    }

    fn reset(&mut self) {
        self.lp_low_mid.reset();
        self.hp_low_mid.reset();
        self.lp_mid_high.reset();
        self.hp_mid_high.reset();
        self.ap_low_lp.reset();
        self.ap_low_hp.reset();
    }

    fn split(&mut self, x: f64) -> [f64; 3] {
        let low_raw = self.lp_low_mid.tick(x);
        let high_raw = self.hp_low_mid.tick(x);
        let low_ap = self.ap_low_lp.tick(low_raw) + self.ap_low_hp.tick(low_raw);
        let mid = self.lp_mid_high.tick(high_raw);
        let high = self.hp_mid_high.tick(high_raw);
        [low_ap, mid, high]
    }
}

#[derive(Debug, Clone, Copy)]
struct BandParams {
    drive_lin: f64,
    threshold_lin: f64,
    knee_db: f64,
    output_gain_lin: f64,
    curve: SoftClipCurve,
    bypass: bool,
}

impl BandParams {
    fn from_config(cfg: &BandConfig) -> Self {
        Self {
            drive_lin: db_to_linear(cfg.drive_db),
            threshold_lin: db_to_linear(cfg.threshold_db),
            knee_db: cfg.knee_db,
            output_gain_lin: db_to_linear(cfg.output_gain_db),
            curve: cfg.curve,
            bypass: cfg.bypass,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct CeilingLimiter {
    ceiling_lin: f64,
    gain: f64,
    release_coeff: f64,
    max_gr_db: f64,
}

impl CeilingLimiter {
    fn new(sample_rate_hz: f64, ceiling_db: f64) -> Self {
        let release_ms = 60.0;
        let coeff = exp_approx(-1000.0 / (sample_rate_hz * release_ms));
        Self {
            ceiling_lin: db_to_linear(ceiling_db),
            gain: 1.0,
            release_coeff: coeff,
            max_gr_db: 0.0,
        }
    }

    fn update(&mut self, sample_rate_hz: f64, ceiling_db: f64) {
        self.ceiling_lin = db_to_linear(ceiling_db);
        self.release_coeff = exp_approx(-1000.0 / (sample_rate_hz * 60.0));
    }

    fn reset(&mut self) {
        self.gain = 1.0;
        self.max_gr_db = 0.0;
    }

    fn process_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let peak = left.abs().max(right.abs());
        let desired = if peak > self.ceiling_lin && peak > MIN_LINEAR_LEVEL {
            self.ceiling_lin / peak
        } else {
            1.0
        };
        if desired < self.gain {
            self.gain = desired;
        } else {
            self.gain = self.release_coeff * self.gain + (1.0 - self.release_coeff) * desired;
        }
        let gr_db = (-linear_to_db(self.gain)).max(0.0);
        if gr_db > self.max_gr_db {
            self.max_gr_db = gr_db;
        }
        let out_l = (left * self.gain).clamp(-self.ceiling_lin, self.ceiling_lin);
        let out_r = (right * self.gain).clamp(-self.ceiling_lin, self.ceiling_lin);
        (sanitize_value(out_l), sanitize_value(out_r))
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct CorrelationTracker {
    cross: f64,
    energy_a: f64,
    energy_b: f64,
    samples: u64,
}

impl CorrelationTracker {
    fn reset(&mut self) {
        self.cross = 0.0;
        self.energy_a = 0.0;
        self.energy_b = 0.0;
        self.samples = 0;
    }

    fn push(&mut self, a: f64, b: f64) {
        self.cross = sanitize_value(self.cross * 0.9995 + a * b);
        self.energy_a = sanitize_value(self.energy_a * 0.9995 + a * a);
        self.energy_b = sanitize_value(self.energy_b * 0.9995 + b * b);
        self.samples = self.samples.saturating_add(1);
    }

    fn value(&self) -> f64 {
        let denom = sqrt_approx(self.energy_a * self.energy_b);
        if self.samples == 0 || denom < MIN_LINEAR_LEVEL {
            return 1.0;
        }
        (self.cross / denom).clamp(-1.0, 1.0)
    }
}

#[derive(Debug, Clone)]
pub struct MultibandClipMaximizer {
    config: MultibandMaximizerConfig,
    band_params: [BandParams; 3],
    crossover_l: Lr4Crossover3Band,
    crossover_r: Lr4Crossover3Band,
    limiter: CeilingLimiter,
    stereo_tracker: CorrelationTracker,
    phase_tracker: CorrelationTracker,
    telemetry: MaximizerTelemetry,
}

impl MultibandClipMaximizer {
    pub fn new(config: MultibandMaximizerConfig) -> Result<Self, MaximizerError> {
        config.validate()?;
        let band_params = [
            BandParams::from_config(&config.low_band),
            BandParams::from_config(&config.mid_band),
            BandParams::from_config(&config.high_band),
        ];
        Ok(Self {
            crossover_l: Lr4Crossover3Band::new(
                config.sample_rate_hz,
                config.low_mid_hz,
                config.mid_high_hz,
            ),
            crossover_r: Lr4Crossover3Band::new(
                config.sample_rate_hz,
                config.low_mid_hz,
                config.mid_high_hz,
            ),
            limiter: CeilingLimiter::new(config.sample_rate_hz, config.ceiling_db),
            stereo_tracker: CorrelationTracker::default(),
            phase_tracker: CorrelationTracker::default(),
            telemetry: MaximizerTelemetry::default(),
            config,
            band_params,
        })
    }

    pub fn set_config(&mut self, config: MultibandMaximizerConfig) -> Result<(), MaximizerError> {
        config.validate()?;
        self.band_params = [
            BandParams::from_config(&config.low_band),
            BandParams::from_config(&config.mid_band),
            BandParams::from_config(&config.high_band),
        ];
        self.crossover_l
            .update(config.sample_rate_hz, config.low_mid_hz, config.mid_high_hz);
        self.crossover_r
            .update(config.sample_rate_hz, config.low_mid_hz, config.mid_high_hz);
        self.limiter
            .update(config.sample_rate_hz, config.ceiling_db);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.crossover_l.reset();
        self.crossover_r.reset();
        self.limiter.reset();
        self.stereo_tracker.reset();
        self.phase_tracker.reset();
        self.telemetry = MaximizerTelemetry::default();
    }

    pub fn config(&self) -> &MultibandMaximizerConfig {
        &self.config
    }

    pub fn telemetry(&self) -> MaximizerTelemetry {
        self.telemetry
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let (out_l, _) = self.process_frame(input, input);
        out_l
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let (clean_l, flushed_l) = sanitize_sample(left);
        let (clean_r, flushed_r) = sanitize_sample(right);
        if flushed_l {
            self.telemetry.denormal_flushed_count =
                self.telemetry.denormal_flushed_count.saturating_add(1);
        }
        if flushed_r {
            self.telemetry.denormal_flushed_count =
                self.telemetry.denormal_flushed_count.saturating_add(1);
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        if self.config.bypass {
            let peak = clean_l.abs().max(clean_r.abs());
            if peak > self.telemetry.output_peak {
                self.telemetry.output_peak = peak;
            }
            return (clean_l, clean_r);
        }

        let bands_l = self.crossover_l.split(clean_l);
        let bands_r = self.crossover_r.split(clean_r);

        let ref_sum_l = bands_l[0] + bands_l[1] + bands_l[2];
        let ref_sum_r = bands_r[0] + bands_r[1] + bands_r[2];

        let mut wet_sum_l = 0.0;
        let mut wet_sum_r = 0.0;
        let mut idx = 0;
        while idx < 3 {
            let p = self.band_params[idx];
            let in_l = bands_l[idx];
            let in_r = bands_r[idx];
            let peak_in = in_l.abs().max(in_r.abs());
            if peak_in > self.telemetry.bands[idx].peak_in {
                self.telemetry.bands[idx].peak_in = peak_in;
            }
            let (out_l, out_r) = if p.bypass {
                (in_l, in_r)
            } else {
                let drv_l = in_l * p.drive_lin;
                let drv_r = in_r * p.drive_lin;
                let clip_l = eval_soft_clip(drv_l, p.threshold_lin, p.knee_db, p.curve);
                let clip_r = eval_soft_clip(drv_r, p.threshold_lin, p.knee_db, p.curve);
                let drv_peak = drv_l.abs().max(drv_r.abs());
                let clip_peak = clip_l.abs().max(clip_r.abs());
                if drv_peak > MIN_LINEAR_LEVEL && clip_peak < drv_peak {
                    let gr_db = linear_to_db(drv_peak / clip_peak.max(MIN_LINEAR_LEVEL)).max(0.0);
                    if gr_db > self.telemetry.bands[idx].max_gr_db {
                        self.telemetry.bands[idx].max_gr_db = gr_db;
                    }
                }
                (clip_l * p.output_gain_lin, clip_r * p.output_gain_lin)
            };
            let peak_out = out_l.abs().max(out_r.abs());
            if peak_out > self.telemetry.bands[idx].peak_out {
                self.telemetry.bands[idx].peak_out = peak_out;
            }
            wet_sum_l += out_l;
            wet_sum_r += out_r;
            idx += 1;
        }

        let mix = self.config.mix;
        let dry_weight = 1.0 - mix;
        let mixed_l = ref_sum_l * dry_weight + wet_sum_l * mix;
        let mixed_r = ref_sum_r * dry_weight + wet_sum_r * mix;

        let (final_l, final_r) = self.limiter.process_stereo(mixed_l, mixed_r);
        self.telemetry.limiter_max_gr_db = self.limiter.max_gr_db;

        let out_peak = final_l.abs().max(final_r.abs());
        if out_peak > self.telemetry.output_peak {
            self.telemetry.output_peak = out_peak;
        }

        self.stereo_tracker.push(final_l, final_r);
        self.phase_tracker.push(ref_sum_l, wet_sum_l);
        self.phase_tracker.push(ref_sum_r, wet_sum_r);

        let stereo_corr = self.stereo_tracker.value();
        let phase_corr = self.phase_tracker.value();
        self.telemetry.stereo_correlation = stereo_corr;
        self.telemetry.phase_coherence = phase_corr;
        self.telemetry.coherence_status = if phase_corr < self.config.coherence_fail_threshold {
            PhaseCoherenceStatus::Divergent
        } else if phase_corr < self.config.coherence_warn_threshold {
            PhaseCoherenceStatus::Warning
        } else {
            PhaseCoherenceStatus::Coherent
        };

        (final_l, final_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), MaximizerError> {
        if left.len() != right.len() {
            return Err(MaximizerError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) = self.process_frame(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), MaximizerError> {
        if left.len() != right.len() {
            return Err(MaximizerError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) = self.process_frame(left[i] as f64, right[i] as f64);
            left[i] = out_l as f32;
            right[i] = out_r as f32;
            i += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
