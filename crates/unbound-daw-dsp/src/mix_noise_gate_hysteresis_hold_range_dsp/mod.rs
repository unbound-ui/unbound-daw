#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_THRESHOLD_DB: f32 = -120.0;
const MAX_THRESHOLD_DB: f32 = 12.0;
const MIN_RANGE_DB: f32 = -120.0;
const MAX_RANGE_DB: f32 = 0.0;
const MIN_ATTACK_MS: f32 = 0.05;
const MAX_ATTACK_MS: f32 = 200.0;
const MIN_HOLD_MS: f32 = 0.0;
const MAX_HOLD_MS: f32 = 5_000.0;
const MIN_RELEASE_MS: f32 = 5.0;
const MAX_RELEASE_MS: f32 = 5_000.0;
const MIN_Q: f32 = 0.2;
const MAX_Q: f32 = 12.0;
const MIN_LOOKAHEAD_MS: f32 = 0.0;
const MAX_LOOKAHEAD_MS: f32 = 10.0;
const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const MAX_BLOCK_FRAMES: usize = 8_192;
const EPS_LINEAR: f32 = 1.0e-12;
const FLOOR_DB: f32 = -240.0;
const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const HALF_PI: f32 = core::f32::consts::FRAC_PI_2;
const LN_2: f32 = core::f32::consts::LN_2;
const LOG2_E: f32 = core::f32::consts::LOG2_E;
const LN_10: f32 = core::f32::consts::LN_10;
const LOG10_2: f32 = core::f32::consts::LOG10_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseGateError {
    InvalidSampleRate,
    InvalidThresholdRange,
    InvalidRangeFloor,
    InvalidAttackTime,
    InvalidHoldTime,
    InvalidReleaseTime,
    InvalidRmsWindow,
    InvalidSidechainCutoff,
    InvalidSidechainQ,
    InvalidLookahead,
    InvalidInputBuffer,
    NonFiniteSample,
}

impl NoiseGateError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidThresholdRange => {
                "开启阈值必须大于或等于关闭阈值，且二者须为有限分贝值（-120 dB 至 +12 dB）"
            }
            Self::InvalidRangeFloor => "衰减幅度下限必须为有限分贝值且位于 -120 dB 至 0 dB 之间",
            Self::InvalidAttackTime => "启动时间必须为有限值且位于 0.05 ms 至 200 ms 之间",
            Self::InvalidHoldTime => "保持时间必须为有限值且位于 0 ms 至 5000 ms 之间",
            Self::InvalidReleaseTime => "释放时间必须为有限值且位于 5 ms 至 5000 ms 之间",
            Self::InvalidRmsWindow => "均方根检测窗口必须为有限值且位于 0.5 ms 至 50 ms 之间",
            Self::InvalidSidechainCutoff => "侧链滤波截止频率无效或高通截止频率不低于低通截止频率",
            Self::InvalidSidechainQ => "侧链滤波器品质因数 Q 必须位于 0.2 至 12.0 之间",
            Self::InvalidLookahead => "前瞻时间必须为有限值且位于 0 ms 至 10 ms 之间",
            Self::InvalidInputBuffer => "输入或输出缓冲区长度不一致或超出单块处理上限",
            Self::NonFiniteSample => "检测到非有限音频采样值（NaN 或无穷大）",
        }
    }
}

impl fmt::Display for NoiseGateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for NoiseGateError {}

#[inline]
pub fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

#[inline]
pub fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline]
pub fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

#[inline]
pub fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    min_f32(max_f32(x, lo), hi)
}

#[inline]
fn floor_i32(x: f32) -> i32 {
    let t = x as i32;
    if (t as f32) > x { t - 1 } else { t }
}

pub fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let i = x.to_bits();
    let guess_bits = 0x1fbd_1df5_u32.wrapping_add(i >> 1);
    let mut g = f32::from_bits(guess_bits);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g
}

pub fn pow2_f32(x: f32) -> f32 {
    if !x.is_finite() {
        if x.is_sign_positive() {
            return f32::MAX;
        }
        return 0.0;
    }
    if x <= -126.0 {
        return 0.0;
    }
    if x >= 127.0 {
        return f32::MAX;
    }
    let n = floor_i32(x);
    let f = x - (n as f32);
    let t = f * LN_2;
    let t2 = t * t;
    let t3 = t2 * t;
    let t4 = t2 * t2;
    let t5 = t4 * t;
    let t6 = t3 * t3;
    let frac = 1.0
        + t
        + t2 * 0.5
        + t3 * (1.0 / 6.0)
        + t4 * (1.0 / 24.0)
        + t5 * (1.0 / 120.0)
        + t6 * (1.0 / 720.0);
    let exp_bits = ((n + 127) as u32) << 23;
    let scale = f32::from_bits(exp_bits);
    frac * scale
}

#[inline]
pub fn exp_f32(x: f32) -> f32 {
    pow2_f32(x * LOG2_E)
}

pub fn log2_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return FLOOR_DB;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 23) & 0xff) as i32) - 127;
    let mant_bits = (bits & 0x007f_ffff) | 0x3f80_0000;
    let mut m = f32::from_bits(mant_bits);
    let mut e = exp as f32;
    if m > core::f32::consts::SQRT_2 {
        m *= 0.5;
        e += 1.0;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    term *= y2;
    sum += term / 3.0;
    term *= y2;
    sum += term / 5.0;
    term *= y2;
    sum += term / 7.0;
    term *= y2;
    sum += term / 9.0;
    let ln_m = 2.0 * sum;
    e + ln_m * LOG2_E
}

#[inline]
pub fn log10_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return FLOOR_DB;
    }
    log2_f32(x) * LOG10_2
}

#[inline]
pub fn pow10_f32(x: f32) -> f32 {
    pow2_f32(x * (LN_10 * LOG2_E))
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() || db <= FLOOR_DB {
        return 0.0;
    }
    pow10_f32(db * 0.05)
}

#[inline]
pub fn linear_to_db(lin: f32) -> f32 {
    let clamped = max_f32(abs_f32(lin), EPS_LINEAR);
    20.0 * log10_f32(clamped)
}

fn wrap_pi(mut x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let k = (x / TAU) as i32;
    x -= (k as f32) * TAU;
    if x > PI {
        x -= TAU;
    } else if x < -PI {
        x += TAU;
    }
    x
}

pub fn sin_f32(x: f32) -> f32 {
    let mut a = wrap_pi(x);
    if a > HALF_PI {
        a = PI - a;
    } else if a < -HALF_PI {
        a = -PI - a;
    }
    let a2 = a * a;
    let a3 = a2 * a;
    let a5 = a3 * a2;
    let a7 = a5 * a2;
    let a9 = a7 * a2;
    a - a3 * (1.0 / 6.0) + a5 * (1.0 / 120.0) - a7 * (1.0 / 5_040.0) + a9 * (1.0 / 362_880.0)
}

#[inline]
pub fn cos_f32(x: f32) -> f32 {
    sin_f32(x + HALF_PI)
}

#[inline]
pub fn time_ms_to_coeff(ms: f32, sample_rate_hz: f32) -> f32 {
    if !ms.is_finite() || ms <= 0.0 || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    let samples = ms * 0.001 * sample_rate_hz;
    if samples <= 0.0 {
        return 0.0;
    }
    clamp_f32(exp_f32(-1.0 / samples), 0.0, 0.999_999)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateState {
    Closed,
    Opening,
    Open,
    Holding,
    Closing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    LinkedMax,
    LinkedAverage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidechainFilterMode {
    Bypass,
    HighPass,
    LowPass,
    BandPass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidechainConfig {
    pub enabled: bool,
    pub mode: SidechainFilterMode,
    pub hpf_hz: f32,
    pub lpf_hz: f32,
    pub q: f32,
    pub listen_monitor: bool,
}

impl Default for SidechainConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: SidechainFilterMode::BandPass,
            hpf_hz: 120.0,
            lpf_hz: 8_000.0,
            q: 0.707,
            listen_monitor: false,
        }
    }
}

impl SidechainConfig {
    pub fn validate(&self, sample_rate_hz: f32) -> Result<(), NoiseGateError> {
        if !self.enabled || self.mode == SidechainFilterMode::Bypass {
            return Ok(());
        }
        let nyquist = sample_rate_hz * 0.49;
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(NoiseGateError::InvalidSidechainQ);
        }
        match self.mode {
            SidechainFilterMode::Bypass => Ok(()),
            SidechainFilterMode::HighPass => {
                if !self.hpf_hz.is_finite() || self.hpf_hz < 20.0 || self.hpf_hz >= nyquist {
                    return Err(NoiseGateError::InvalidSidechainCutoff);
                }
                Ok(())
            }
            SidechainFilterMode::LowPass => {
                if !self.lpf_hz.is_finite() || self.lpf_hz < 20.0 || self.lpf_hz >= nyquist {
                    return Err(NoiseGateError::InvalidSidechainCutoff);
                }
                Ok(())
            }
            SidechainFilterMode::BandPass => {
                if !self.hpf_hz.is_finite()
                    || !self.lpf_hz.is_finite()
                    || self.hpf_hz < 20.0
                    || self.lpf_hz >= nyquist
                    || self.hpf_hz >= self.lpf_hz
                {
                    return Err(NoiseGateError::InvalidSidechainCutoff);
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidechainBiquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Default for SidechainBiquad {
    fn default() -> Self {
        Self::bypass()
    }
}

impl SidechainBiquad {
    pub fn bypass() -> Self {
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

    pub fn configure_hpf(&mut self, cutoff_hz: f32, q: f32, sample_rate_hz: f32) {
        let omega = TAU * clamp_f32(cutoff_hz, 20.0, sample_rate_hz * 0.49) / sample_rate_hz;
        let sn = sin_f32(omega);
        let cs = cos_f32(omega);
        let alpha = sn / (2.0 * clamp_f32(q, MIN_Q, MAX_Q));
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_plus_cs = 1.0 + cs;
        self.b0 = (one_plus_cs * 0.5) * inv_a0;
        self.b1 = -one_plus_cs * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cs) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    pub fn configure_lpf(&mut self, cutoff_hz: f32, q: f32, sample_rate_hz: f32) {
        let omega = TAU * clamp_f32(cutoff_hz, 20.0, sample_rate_hz * 0.49) / sample_rate_hz;
        let sn = sin_f32(omega);
        let cs = cos_f32(omega);
        let alpha = sn / (2.0 * clamp_f32(q, MIN_Q, MAX_Q));
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_minus_cs = 1.0 - cs;
        self.b0 = (one_minus_cs * 0.5) * inv_a0;
        self.b1 = one_minus_cs * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cs) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    pub fn configure_bypass(&mut self) {
        self.b0 = 1.0;
        self.b1 = 0.0;
        self.b2 = 0.0;
        self.a1 = 0.0;
        self.a2 = 0.0;
    }

    #[inline]
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        let next_z1 = self.b1 * x - self.a1 * y + self.z2;
        let next_z2 = self.b2 * x - self.a2 * y;
        self.z1 = if abs_f32(next_z1) < 1.0e-20 {
            0.0
        } else {
            next_z1
        };
        self.z2 = if abs_f32(next_z2) < 1.0e-20 {
            0.0
        } else {
            next_z2
        };
        y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SidechainFilterPair {
    hpf: SidechainBiquad,
    lpf: SidechainBiquad,
    use_hpf: bool,
    use_lpf: bool,
}

impl SidechainFilterPair {
    fn bypass() -> Self {
        Self {
            hpf: SidechainBiquad::bypass(),
            lpf: SidechainBiquad::bypass(),
            use_hpf: false,
            use_lpf: false,
        }
    }

    fn configure(&mut self, cfg: &SidechainConfig, sample_rate_hz: f32) {
        if !cfg.enabled || cfg.mode == SidechainFilterMode::Bypass {
            self.use_hpf = false;
            self.use_lpf = false;
            self.hpf.configure_bypass();
            self.lpf.configure_bypass();
            return;
        }
        match cfg.mode {
            SidechainFilterMode::Bypass => {
                self.use_hpf = false;
                self.use_lpf = false;
                self.hpf.configure_bypass();
                self.lpf.configure_bypass();
            }
            SidechainFilterMode::HighPass => {
                self.use_hpf = true;
                self.use_lpf = false;
                self.hpf.configure_hpf(cfg.hpf_hz, cfg.q, sample_rate_hz);
                self.lpf.configure_bypass();
            }
            SidechainFilterMode::LowPass => {
                self.use_hpf = false;
                self.use_lpf = true;
                self.hpf.configure_bypass();
                self.lpf.configure_lpf(cfg.lpf_hz, cfg.q, sample_rate_hz);
            }
            SidechainFilterMode::BandPass => {
                self.use_hpf = true;
                self.use_lpf = true;
                self.hpf.configure_hpf(cfg.hpf_hz, cfg.q, sample_rate_hz);
                self.lpf.configure_lpf(cfg.lpf_hz, cfg.q, sample_rate_hz);
            }
        }
    }

    #[inline]
    fn reset(&mut self) {
        self.hpf.reset();
        self.lpf.reset();
    }

    #[inline]
    fn process(&mut self, mut x: f32) -> f32 {
        if self.use_hpf {
            x = self.hpf.process_sample(x);
        }
        if self.use_lpf {
            x = self.lpf.process_sample(x);
        }
        x
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseGateConfig {
    pub sample_rate_hz: f32,
    pub open_threshold_db: f32,
    pub close_threshold_db: f32,
    pub range_db: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub detector_mode: DetectorMode,
    pub rms_window_ms: f32,
    pub stereo_link: StereoLinkMode,
    pub lookahead_ms: f32,
    pub sidechain: SidechainConfig,
    pub invert: bool,
}

impl Default for NoiseGateConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            open_threshold_db: -32.0,
            close_threshold_db: -38.0,
            range_db: -60.0,
            attack_ms: 1.0,
            hold_ms: 50.0,
            release_ms: 150.0,
            detector_mode: DetectorMode::Peak,
            rms_window_ms: 5.0,
            stereo_link: StereoLinkMode::LinkedMax,
            lookahead_ms: 0.0,
            sidechain: SidechainConfig::default(),
            invert: false,
        }
    }
}

impl NoiseGateConfig {
    pub fn validate(&self) -> Result<(), NoiseGateError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(NoiseGateError::InvalidSampleRate);
        }
        if !self.open_threshold_db.is_finite()
            || !self.close_threshold_db.is_finite()
            || self.open_threshold_db < MIN_THRESHOLD_DB
            || self.open_threshold_db > MAX_THRESHOLD_DB
            || self.close_threshold_db < MIN_THRESHOLD_DB
            || self.close_threshold_db > MAX_THRESHOLD_DB
            || self.open_threshold_db < self.close_threshold_db
        {
            return Err(NoiseGateError::InvalidThresholdRange);
        }
        if !self.range_db.is_finite()
            || self.range_db < MIN_RANGE_DB
            || self.range_db > MAX_RANGE_DB
        {
            return Err(NoiseGateError::InvalidRangeFloor);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(NoiseGateError::InvalidAttackTime);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS {
            return Err(NoiseGateError::InvalidHoldTime);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(NoiseGateError::InvalidReleaseTime);
        }
        if !self.rms_window_ms.is_finite() || self.rms_window_ms < 0.5 || self.rms_window_ms > 50.0
        {
            return Err(NoiseGateError::InvalidRmsWindow);
        }
        if !self.lookahead_ms.is_finite()
            || self.lookahead_ms < MIN_LOOKAHEAD_MS
            || self.lookahead_ms > MAX_LOOKAHEAD_MS
        {
            return Err(NoiseGateError::InvalidLookahead);
        }
        let lookahead_samples = (self.lookahead_ms * 0.001 * self.sample_rate_hz) as usize;
        if lookahead_samples >= MAX_LOOKAHEAD_SAMPLES {
            return Err(NoiseGateError::InvalidLookahead);
        }
        self.sidechain.validate(self.sample_rate_hz)?;
        Ok(())
    }

    #[inline]
    pub fn hysteresis_db(&self) -> f32 {
        self.open_threshold_db - self.close_threshold_db
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GateTelemetry {
    pub state: GateState,
    pub gain_linear: f32,
    pub gain_reduction_db: f32,
    pub detector_level_db: f32,
    pub sidechain_peak_db: f32,
    pub hold_remaining_samples: u32,
    pub open_count: u64,
    pub close_count: u64,
}

pub struct NoiseGateProcessor {
    config: NoiseGateConfig,
    state: GateState,
    attack_coeff: f32,
    release_coeff: f32,
    rms_coeff: f32,
    range_linear: f32,
    hold_samples: u32,
    lookahead_samples: usize,
    hold_counter: u32,
    gain_linear: f32,
    rms_sq: f32,
    detector_level_db: f32,
    sidechain_peak_db: f32,
    open_count: u64,
    close_count: u64,
    sc_left: SidechainFilterPair,
    sc_right: SidechainFilterPair,
    delay_l: [f32; MAX_LOOKAHEAD_SAMPLES],
    delay_r: [f32; MAX_LOOKAHEAD_SAMPLES],
    delay_write: usize,
}

impl NoiseGateProcessor {
    pub fn new(config: NoiseGateConfig) -> Result<Self, NoiseGateError> {
        config.validate()?;
        let mut proc_unit = Self {
            config,
            state: GateState::Closed,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            rms_coeff: 0.0,
            range_linear: 0.0,
            hold_samples: 0,
            lookahead_samples: 0,
            hold_counter: 0,
            gain_linear: 0.0,
            rms_sq: 0.0,
            detector_level_db: FLOOR_DB,
            sidechain_peak_db: FLOOR_DB,
            open_count: 0,
            close_count: 0,
            sc_left: SidechainFilterPair::bypass(),
            sc_right: SidechainFilterPair::bypass(),
            delay_l: [0.0; MAX_LOOKAHEAD_SAMPLES],
            delay_r: [0.0; MAX_LOOKAHEAD_SAMPLES],
            delay_write: 0,
        };
        proc_unit.recompute_derived();
        proc_unit.gain_linear = proc_unit.range_linear;
        Ok(proc_unit)
    }

    pub fn update_config(&mut self, config: NoiseGateConfig) -> Result<(), NoiseGateError> {
        config.validate()?;
        self.config = config;
        self.recompute_derived();
        self.gain_linear = clamp_f32(self.gain_linear, self.range_linear, 1.0);
        if self.hold_counter > self.hold_samples {
            self.hold_counter = self.hold_samples;
        }
        Ok(())
    }

    fn recompute_derived(&mut self) {
        let sr = self.config.sample_rate_hz;
        self.attack_coeff = time_ms_to_coeff(self.config.attack_ms, sr);
        self.release_coeff = time_ms_to_coeff(self.config.release_ms, sr);
        self.rms_coeff = time_ms_to_coeff(self.config.rms_window_ms, sr);
        self.range_linear = if self.config.range_db <= MIN_RANGE_DB + 0.000_1 {
            0.0
        } else {
            clamp_f32(db_to_linear(self.config.range_db), 0.0, 1.0)
        };
        let hold_f = self.config.hold_ms * 0.001 * sr;
        self.hold_samples = if hold_f <= 0.0 { 0 } else { hold_f as u32 };
        self.lookahead_samples = (self.config.lookahead_ms * 0.001 * sr) as usize;
        if self.lookahead_samples >= MAX_LOOKAHEAD_SAMPLES {
            self.lookahead_samples = MAX_LOOKAHEAD_SAMPLES - 1;
        }
        self.sc_left.configure(&self.config.sidechain, sr);
        self.sc_right.configure(&self.config.sidechain, sr);
    }

    pub fn reset(&mut self) {
        self.state = GateState::Closed;
        self.hold_counter = 0;
        self.gain_linear = self.range_linear;
        self.rms_sq = 0.0;
        self.detector_level_db = FLOOR_DB;
        self.sidechain_peak_db = FLOOR_DB;
        self.open_count = 0;
        self.close_count = 0;
        self.sc_left.reset();
        self.sc_right.reset();
        self.delay_l = [0.0; MAX_LOOKAHEAD_SAMPLES];
        self.delay_r = [0.0; MAX_LOOKAHEAD_SAMPLES];
        self.delay_write = 0;
    }

    #[inline]
    pub fn config(&self) -> &NoiseGateConfig {
        &self.config
    }

    #[inline]
    pub fn state(&self) -> GateState {
        self.state
    }

    #[inline]
    pub fn current_gain_linear(&self) -> f32 {
        self.gain_linear
    }

    #[inline]
    pub fn current_gain_reduction_db(&self) -> f32 {
        let eff_gain = max_f32(self.gain_linear, EPS_LINEAR);
        min_f32(0.0, linear_to_db(eff_gain))
    }

    #[inline]
    pub fn hold_remaining_samples(&self) -> u32 {
        self.hold_counter
    }

    #[inline]
    pub fn is_open(&self) -> bool {
        matches!(
            self.state,
            GateState::Opening | GateState::Open | GateState::Holding
        )
    }

    pub fn telemetry(&self) -> GateTelemetry {
        GateTelemetry {
            state: self.state,
            gain_linear: self.gain_linear,
            gain_reduction_db: self.current_gain_reduction_db(),
            detector_level_db: self.detector_level_db,
            sidechain_peak_db: self.sidechain_peak_db,
            hold_remaining_samples: self.hold_counter,
            open_count: self.open_count,
            close_count: self.close_count,
        }
    }

    #[inline]
    fn step_detector(&mut self, sc_l: f32, sc_r: f32) -> f32 {
        let filtered_l = self.sc_left.process(sc_l);
        let filtered_r = self.sc_right.process(sc_r);
        let abs_l = abs_f32(filtered_l);
        let abs_r = abs_f32(filtered_r);
        let peak = match self.config.stereo_link {
            StereoLinkMode::LinkedMax => max_f32(abs_l, abs_r),
            StereoLinkMode::LinkedAverage => 0.5 * (abs_l + abs_r),
        };
        let sc_db = if peak <= EPS_LINEAR {
            FLOOR_DB
        } else {
            linear_to_db(peak)
        };
        self.sidechain_peak_db = sc_db;

        let level = match self.config.detector_mode {
            DetectorMode::Peak => peak,
            DetectorMode::Rms => {
                let sq = peak * peak;
                self.rms_sq = self.rms_coeff * self.rms_sq + (1.0 - self.rms_coeff) * sq;
                sqrt_f32(self.rms_sq)
            }
        };
        let level_db = if level <= EPS_LINEAR {
            FLOOR_DB
        } else {
            linear_to_db(level)
        };
        self.detector_level_db = level_db;
        level_db
    }

    #[inline]
    fn step_gate_fsm(&mut self, level_db: f32) {
        let open_th = self.config.open_threshold_db;
        let close_th = self.config.close_threshold_db;
        match self.state {
            GateState::Closed => {
                if level_db >= open_th {
                    self.state = GateState::Opening;
                    self.hold_counter = self.hold_samples;
                    self.open_count = self.open_count.saturating_add(1);
                }
            }
            GateState::Opening => {
                if level_db <= close_th {
                    if self.hold_samples > 0 {
                        self.state = GateState::Holding;
                        self.hold_counter = self.hold_samples;
                    } else {
                        self.state = GateState::Closing;
                    }
                } else if self.gain_linear >= 0.999 {
                    self.state = GateState::Open;
                    self.gain_linear = 1.0;
                }
            }
            GateState::Open => {
                if level_db <= close_th {
                    if self.hold_samples > 0 {
                        self.state = GateState::Holding;
                        self.hold_counter = self.hold_samples;
                    } else {
                        self.state = GateState::Closing;
                    }
                }
            }
            GateState::Holding => {
                if level_db >= open_th || level_db > close_th {
                    self.state = GateState::Open;
                    self.hold_counter = self.hold_samples;
                } else if self.hold_counter > 1 {
                    self.hold_counter -= 1;
                } else {
                    self.hold_counter = 0;
                    self.state = GateState::Closing;
                }
            }
            GateState::Closing => {
                if level_db >= open_th {
                    self.state = GateState::Opening;
                    self.hold_counter = self.hold_samples;
                    self.open_count = self.open_count.saturating_add(1);
                } else if self.gain_linear <= self.range_linear + 0.000_5 {
                    self.state = GateState::Closed;
                    self.gain_linear = self.range_linear;
                    self.close_count = self.close_count.saturating_add(1);
                }
            }
        }

        let target = match self.state {
            GateState::Opening | GateState::Open | GateState::Holding => 1.0,
            GateState::Closed | GateState::Closing => self.range_linear,
        };
        let coeff = if target > self.gain_linear {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let next = coeff * self.gain_linear + (1.0 - coeff) * target;
        self.gain_linear = clamp_f32(next, self.range_linear, 1.0);
        if self.state == GateState::Opening && self.gain_linear >= 0.999 {
            self.state = GateState::Open;
            self.gain_linear = 1.0;
        } else if self.state == GateState::Closing
            && self.gain_linear <= self.range_linear + 0.000_5
        {
            self.state = GateState::Closed;
            self.gain_linear = self.range_linear;
            self.close_count = self.close_count.saturating_add(1);
        }
    }

    #[inline]
    fn push_delay(&mut self, left: f32, right: f32) -> (f32, f32) {
        if self.lookahead_samples == 0 {
            return (left, right);
        }
        let w = self.delay_write;
        self.delay_l[w] = left;
        self.delay_r[w] = right;
        let r = (w + MAX_LOOKAHEAD_SAMPLES - self.lookahead_samples) % MAX_LOOKAHEAD_SAMPLES;
        let out_l = self.delay_l[r];
        let out_r = self.delay_r[r];
        self.delay_write = (w + 1) % MAX_LOOKAHEAD_SAMPLES;
        (out_l, out_r)
    }

    #[inline]
    fn effective_gain(&self) -> f32 {
        if self.config.invert {
            clamp_f32(
                1.0 - self.gain_linear + self.range_linear,
                self.range_linear,
                1.0,
            )
        } else {
            self.gain_linear
        }
    }

    pub fn process_sample_mono(
        &mut self,
        input: f32,
        external_sc: Option<f32>,
    ) -> Result<f32, NoiseGateError> {
        let sc = match external_sc {
            Some(v) => v,
            None => input,
        };
        if !input.is_finite() || !sc.is_finite() {
            return Err(NoiseGateError::NonFiniteSample);
        }
        let filtered_sc = self.sc_left.process(sc);
        let abs_sc = abs_f32(filtered_sc);
        let sc_db = if abs_sc <= EPS_LINEAR {
            FLOOR_DB
        } else {
            linear_to_db(abs_sc)
        };
        self.sidechain_peak_db = sc_db;

        let level = match self.config.detector_mode {
            DetectorMode::Peak => abs_sc,
            DetectorMode::Rms => {
                let sq = abs_sc * abs_sc;
                self.rms_sq = self.rms_coeff * self.rms_sq + (1.0 - self.rms_coeff) * sq;
                sqrt_f32(self.rms_sq)
            }
        };
        let level_db = if level <= EPS_LINEAR {
            FLOOR_DB
        } else {
            linear_to_db(level)
        };
        self.detector_level_db = level_db;

        self.step_gate_fsm(level_db);
        let (delayed_l, _) = self.push_delay(input, input);
        if self.config.sidechain.listen_monitor {
            return Ok(filtered_sc);
        }
        Ok(delayed_l * self.effective_gain())
    }

    pub fn process_sample_stereo(
        &mut self,
        left: f32,
        right: f32,
        external_sc_l: Option<f32>,
        external_sc_r: Option<f32>,
    ) -> Result<(f32, f32), NoiseGateError> {
        let sc_l = match external_sc_l {
            Some(v) => v,
            None => left,
        };
        let sc_r = match external_sc_r {
            Some(v) => v,
            None => right,
        };
        if !left.is_finite() || !right.is_finite() || !sc_l.is_finite() || !sc_r.is_finite() {
            return Err(NoiseGateError::NonFiniteSample);
        }
        let level_db = self.step_detector(sc_l, sc_r);
        self.step_gate_fsm(level_db);
        let (dl, dr) = self.push_delay(left, right);
        if self.config.sidechain.listen_monitor {
            return Ok((sc_l, sc_r));
        }
        let g = self.effective_gain();
        Ok((dl * g, dr * g))
    }

    pub fn process_block_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        ext_sc_l: Option<&[f32]>,
        ext_sc_r: Option<&[f32]>,
    ) -> Result<(), NoiseGateError> {
        let n = in_l.len();
        if n > MAX_BLOCK_FRAMES || in_r.len() != n || out_l.len() != n || out_r.len() != n {
            return Err(NoiseGateError::InvalidInputBuffer);
        }
        if let Some(sl) = ext_sc_l
            && sl.len() != n
        {
            return Err(NoiseGateError::InvalidInputBuffer);
        }
        if let Some(sr) = ext_sc_r
            && sr.len() != n
        {
            return Err(NoiseGateError::InvalidInputBuffer);
        }
        for i in 0..n {
            let sl = ext_sc_l.map(|buf| buf[i]);
            let sr = ext_sc_r.map(|buf| buf[i]);
            let (ol, or) = self.process_sample_stereo(in_l[i], in_r[i], sl, sr)?;
            out_l[i] = ol;
            out_r[i] = or;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
