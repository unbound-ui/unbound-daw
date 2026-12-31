use core::error::Error;
use core::fmt;

const MAX_LOOKAHEAD_SAMPLES: usize = 256;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_TARGET_FREQ_HZ: f32 = 1_200.0;
const MAX_TARGET_FREQ_HZ: f32 = 16_000.0;
const MIN_SECONDARY_FREQ_HZ: f32 = 1_800.0;
const MAX_SECONDARY_FREQ_HZ: f32 = 18_000.0;
const MIN_Q: f32 = 0.35;
const MAX_Q: f32 = 12.0;
const MIN_THRESHOLD_DB: f32 = -60.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 20.0;
const MIN_MAX_REDUCTION_DB: f32 = 0.0;
const MAX_MAX_REDUCTION_DB: f32 = 36.0;
const MIN_KNEE_WIDTH_DB: f32 = 0.0;
const MAX_KNEE_WIDTH_DB: f32 = 18.0;
const MIN_ATTACK_MS: f32 = 0.05;
const MAX_ATTACK_MS: f32 = 80.0;
const MIN_RELEASE_MS: f32 = 2.0;
const MAX_RELEASE_MS: f32 = 500.0;
const MIN_HOLD_MS: f32 = 0.0;
const MAX_HOLD_MS: f32 = 100.0;
const MIN_MAKEUP_DB: f32 = -12.0;
const MAX_MAKEUP_DB: f32 = 12.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const FLOOR_LINEAR: f64 = 1.0e-7;
const FLOOR_DB: f64 = -140.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeEsserError {
    InvalidSampleRate,
    InvalidFrequency,
    InvalidSecondaryFrequency,
    InvalidQ,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidRangeDb,
    InvalidKneeWidthDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidHoldMs,
    InvalidLookaheadSamples,
    InvalidFormantSensitivity,
    InvalidStereoLink,
    InvalidAutoMakeupDb,
    ChannelCountMismatch,
    NonFiniteInput,
}

impl DeEsserError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000.0 至 384000.0 Hz 之间",
            Self::InvalidFrequency => "主齿音目标频率必须为有限值且位于合法频带与奈奎斯特上限内",
            Self::InvalidSecondaryFrequency => {
                "次级共振峰检测频率必须为有限值且位于合法频带与奈奎斯特上限内"
            }
            Self::InvalidQ => "品质因数 Q 必须为有限值且位于 0.35 至 12.0 之间",
            Self::InvalidThresholdDb => "触发阈值必须为有限值且位于 -60.0 至 0.0 dB 之间",
            Self::InvalidRatio => "压缩比必须为有限值且位于 1.0 至 20.0 之间",
            Self::InvalidRangeDb => "最大衰减深度必须为有限值且位于 0.0 至 36.0 dB 之间",
            Self::InvalidKneeWidthDb => "拐点宽度必须为有限值且位于 0.0 至 18.0 dB 之间",
            Self::InvalidAttackMs => "启动时间必须为有限值且位于 0.05 至 80.0 ms 之间",
            Self::InvalidReleaseMs => "释放时间必须为有限值且位于 2.0 至 500.0 ms 之间",
            Self::InvalidHoldMs => "保持时间必须为有限值且位于 0.0 至 100.0 ms 之间",
            Self::InvalidLookaheadSamples => "前瞻采样点数不得超过固定上限 256",
            Self::InvalidFormantSensitivity => "共振峰相对灵敏度必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidStereoLink => "立体声联动系数必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidAutoMakeupDb => "输出补偿增益必须为有限值且位于 -12.0 至 12.0 dB 之间",
            Self::ChannelCountMismatch => "左右声道缓冲区长度不一致",
            Self::NonFiniteInput => "输入音频采样包含非有限值（NaN 或无穷大）",
        }
    }
}

impl fmt::Display for DeEsserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for DeEsserError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeEsserMode {
    SplitBand,
    Wideband,
    DynamicBell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorFilterMode {
    BandPass,
    HighPass,
    DualFormant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListenMode {
    Output,
    DetectorDelta,
    Sidechain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KneeMode {
    Hard,
    Soft,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeEsserConfig {
    pub sample_rate_hz: f32,
    pub target_freq_hz: f32,
    pub secondary_formant_hz: f32,
    pub q: f32,
    pub threshold_db: f32,
    pub ratio: f32,
    pub max_reduction_db: f32,
    pub knee_width_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub hold_ms: f32,
    pub lookahead_samples: usize,
    pub formant_sensitivity: f32,
    pub stereo_link: f32,
    pub auto_makeup_db: f32,
    pub mode: DeEsserMode,
    pub detector_mode: DetectorFilterMode,
    pub listen_mode: ListenMode,
    pub knee_mode: KneeMode,
}

impl DeEsserConfig {
    pub fn vocal_sibilance_preset(sample_rate_hz: f32) -> Result<Self, DeEsserError> {
        let nyquist_cap = sample_rate_hz * 0.45;
        let primary = if nyquist_cap < 6_800.0 {
            nyquist_cap * 0.72
        } else {
            6_800.0
        };
        let secondary = if nyquist_cap < 9_200.0 {
            nyquist_cap * 0.88
        } else {
            9_200.0
        };
        let config = Self {
            sample_rate_hz,
            target_freq_hz: primary,
            secondary_formant_hz: secondary,
            q: 2.2,
            threshold_db: -24.0,
            ratio: 6.0,
            max_reduction_db: 12.0,
            knee_width_db: 6.0,
            attack_ms: 0.6,
            release_ms: 48.0,
            hold_ms: 4.0,
            lookahead_samples: 32,
            formant_sensitivity: 0.65,
            stereo_link: 0.8,
            auto_makeup_db: 0.0,
            mode: DeEsserMode::SplitBand,
            detector_mode: DetectorFilterMode::DualFormant,
            listen_mode: ListenMode::Output,
            knee_mode: KneeMode::Soft,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn broadcast_harshness_preset(sample_rate_hz: f32) -> Result<Self, DeEsserError> {
        let nyquist_cap = sample_rate_hz * 0.45;
        let primary = if nyquist_cap < 4_600.0 {
            nyquist_cap * 0.68
        } else {
            4_600.0
        };
        let secondary = if nyquist_cap < 7_800.0 {
            nyquist_cap * 0.85
        } else {
            7_800.0
        };
        let config = Self {
            sample_rate_hz,
            target_freq_hz: primary,
            secondary_formant_hz: secondary,
            q: 1.6,
            threshold_db: -22.0,
            ratio: 4.5,
            max_reduction_db: 9.0,
            knee_width_db: 8.0,
            attack_ms: 1.2,
            release_ms: 75.0,
            hold_ms: 6.0,
            lookahead_samples: 48,
            formant_sensitivity: 0.5,
            stereo_link: 1.0,
            auto_makeup_db: 0.0,
            mode: DeEsserMode::DynamicBell,
            detector_mode: DetectorFilterMode::BandPass,
            listen_mode: ListenMode::Output,
            knee_mode: KneeMode::Soft,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), DeEsserError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DeEsserError::InvalidSampleRate);
        }
        let nyquist_limit = self.sample_rate_hz * 0.46;
        if !self.target_freq_hz.is_finite()
            || self.target_freq_hz < MIN_TARGET_FREQ_HZ
            || self.target_freq_hz > MAX_TARGET_FREQ_HZ
            || self.target_freq_hz >= nyquist_limit
        {
            return Err(DeEsserError::InvalidFrequency);
        }
        if !self.secondary_formant_hz.is_finite()
            || self.secondary_formant_hz < MIN_SECONDARY_FREQ_HZ
            || self.secondary_formant_hz > MAX_SECONDARY_FREQ_HZ
            || self.secondary_formant_hz >= nyquist_limit
        {
            return Err(DeEsserError::InvalidSecondaryFrequency);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(DeEsserError::InvalidQ);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(DeEsserError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(DeEsserError::InvalidRatio);
        }
        if !self.max_reduction_db.is_finite()
            || self.max_reduction_db < MIN_MAX_REDUCTION_DB
            || self.max_reduction_db > MAX_MAX_REDUCTION_DB
        {
            return Err(DeEsserError::InvalidRangeDb);
        }
        if !self.knee_width_db.is_finite()
            || self.knee_width_db < MIN_KNEE_WIDTH_DB
            || self.knee_width_db > MAX_KNEE_WIDTH_DB
        {
            return Err(DeEsserError::InvalidKneeWidthDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(DeEsserError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(DeEsserError::InvalidReleaseMs);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS {
            return Err(DeEsserError::InvalidHoldMs);
        }
        if self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(DeEsserError::InvalidLookaheadSamples);
        }
        if !self.formant_sensitivity.is_finite()
            || self.formant_sensitivity < 0.0
            || self.formant_sensitivity > 1.0
        {
            return Err(DeEsserError::InvalidFormantSensitivity);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(DeEsserError::InvalidStereoLink);
        }
        if !self.auto_makeup_db.is_finite()
            || self.auto_makeup_db < MIN_MAKEUP_DB
            || self.auto_makeup_db > MAX_MAKEUP_DB
        {
            return Err(DeEsserError::InvalidAutoMakeupDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeEsserTelemetry {
    pub current_reduction_db: f32,
    pub peak_reduction_db: f32,
    pub detector_level_db: f32,
    pub body_level_db: f32,
    pub active_frames: u64,
    pub sibilance_triggered: bool,
}

impl DeEsserTelemetry {
    fn empty() -> Self {
        Self {
            current_reduction_db: 0.0,
            peak_reduction_db: 0.0,
            detector_level_db: FLOOR_DB as f32,
            body_level_db: FLOOR_DB as f32,
            active_frames: 0,
            sibilance_triggered: false,
        }
    }
}

mod math {
    const LN_2: f64 = core::f64::consts::LN_2;
    const LN_10: f64 = core::f64::consts::LN_10;
    const LOG10_E: f64 = core::f64::consts::LOG10_E;
    const PI: f64 = core::f64::consts::PI;
    const TAU: f64 = core::f64::consts::TAU;
    const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
    const SQRT_2: f64 = core::f64::consts::SQRT_2;

    pub fn fabs_f64(x: f64) -> f64 {
        f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
    }

    pub fn floor_f64(x: f64) -> f64 {
        let i = x as i64;
        let f = i as f64;
        if f > x { (i - 1) as f64 } else { f }
    }

    pub fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
        if x < lo {
            lo
        } else if x > hi {
            hi
        } else {
            x
        }
    }

    pub fn sqrt_f64(x: f64) -> f64 {
        if x <= 0.0 || !x.is_finite() {
            return 0.0;
        }
        let bits = x.to_bits();
        let guess_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
        let mut y = f64::from_bits(guess_bits);
        if y == 0.0 || !y.is_finite() {
            y = 1.0;
        }
        let mut step = 0usize;
        while step < 5 {
            y = 0.5 * (y + x / y);
            step += 1;
        }
        y
    }

    pub fn ln_f64(x: f64) -> f64 {
        if x <= 0.0 || !x.is_finite() {
            return -80.0;
        }
        let bits = x.to_bits();
        let raw_exp = ((bits >> 52) & 0x7ff) as i64;
        let mut exponent = raw_exp - 1023;
        let mantissa_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
        let mut m = f64::from_bits(mantissa_bits);
        if m > SQRT_2 {
            m *= 0.5;
            exponent += 1;
        }
        let t = (m - 1.0) / (m + 1.0);
        let t2 = t * t;
        let mut term = t;
        let mut sum = term;
        let mut denom = 3.0;
        let mut step = 0usize;
        while step < 7 {
            term *= t2;
            sum += term / denom;
            denom += 2.0;
            step += 1;
        }
        2.0 * sum + (exponent as f64) * LN_2
    }

    pub fn exp_f64(x: f64) -> f64 {
        if !x.is_finite() {
            return if x > 0.0 { 1.0e30 } else { 0.0 };
        }
        let clamped = clamp_f64(x, -80.0, 80.0);
        let kf = floor_f64(clamped / LN_2 + 0.5);
        let k = kf as i64;
        let r = clamped - kf * LN_2;
        let mut poly = 1.0;
        let mut term = 1.0;
        let mut n = 1.0;
        let mut step = 0usize;
        while step < 10 {
            term *= r / n;
            poly += term;
            n += 1.0;
            step += 1;
        }
        let biased = ((1023 + k) as u64) << 52;
        poly * f64::from_bits(biased)
    }

    pub fn log10_f64(x: f64) -> f64 {
        ln_f64(x) * LOG10_E
    }

    pub fn pow10_f64(x: f64) -> f64 {
        exp_f64(x * LN_10)
    }

    pub fn sin_cos_f64(angle: f64) -> (f64, f64) {
        let wrapped = angle - TAU * floor_f64((angle + PI) / TAU);
        let (reduced, sign_cos) = if wrapped > FRAC_PI_2 {
            (PI - wrapped, -1.0)
        } else if wrapped < -FRAC_PI_2 {
            (-PI - wrapped, -1.0)
        } else {
            (wrapped, 1.0)
        };
        let x2 = reduced * reduced;
        let sin_val = reduced
            * (1.0
                - x2 * (1.0 / 6.0
                    - x2 * (1.0 / 120.0
                        - x2 * (1.0 / 5_040.0 - x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))));
        let cos_core = 1.0
            - x2 * (0.5
                - x2 * (1.0 / 24.0
                    - x2 * (1.0 / 720.0 - x2 * (1.0 / 40_320.0 - x2 / 3_628_800.0))));
        (sin_val, cos_core * sign_cos)
    }

    pub fn db_to_lin(db: f64) -> f64 {
        pow10_f64(db * 0.05)
    }

    pub fn lin_to_db(lin: f64, floor_lin: f64, floor_db: f64) -> f64 {
        let abs = fabs_f64(lin);
        if abs <= floor_lin {
            floor_db
        } else {
            20.0 * log10_f64(abs)
        }
    }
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
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn low_pass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let safe_freq = math::clamp_f64(freq_hz, 20.0, sample_rate_hz * 0.46);
        let omega = core::f64::consts::TAU * safe_freq / sample_rate_hz;
        let (sin_w, cos_w) = math::sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let norm = 1.0 / (1.0 + alpha);
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (one_minus_cos * 0.5) * norm,
            b1: one_minus_cos * norm,
            b2: (one_minus_cos * 0.5) * norm,
            a1: (-2.0 * cos_w) * norm,
            a2: (1.0 - alpha) * norm,
        }
    }

    fn high_pass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let safe_freq = math::clamp_f64(freq_hz, 20.0, sample_rate_hz * 0.46);
        let omega = core::f64::consts::TAU * safe_freq / sample_rate_hz;
        let (sin_w, cos_w) = math::sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let norm = 1.0 / (1.0 + alpha);
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (one_plus_cos * 0.5) * norm,
            b1: -one_plus_cos * norm,
            b2: (one_plus_cos * 0.5) * norm,
            a1: (-2.0 * cos_w) * norm,
            a2: (1.0 - alpha) * norm,
        }
    }

    fn band_pass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let safe_freq = math::clamp_f64(freq_hz, 20.0, sample_rate_hz * 0.46);
        let omega = core::f64::consts::TAU * safe_freq / sample_rate_hz;
        let (sin_w, cos_w) = math::sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let norm = 1.0 / (1.0 + alpha);
        Self {
            b0: alpha * norm,
            b1: 0.0,
            b2: -alpha * norm,
            a1: (-2.0 * cos_w) * norm,
            a2: (1.0 - alpha) * norm,
        }
    }

    fn peaking_eq(sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        let safe_freq = math::clamp_f64(freq_hz, 20.0, sample_rate_hz * 0.46);
        let omega = core::f64::consts::TAU * safe_freq / sample_rate_hz;
        let (sin_w, cos_w) = math::sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let amp = math::pow10_f64(gain_db * 0.025);
        let norm = 1.0 / (1.0 + alpha / amp);
        Self {
            b0: (1.0 + alpha * amp) * norm,
            b1: (-2.0 * cos_w) * norm,
            b2: (1.0 - alpha * amp) * norm,
            a1: (-2.0 * cos_w) * norm,
            a2: (1.0 - alpha / amp) * norm,
        }
    }
}

#[derive(Debug, Clone, Copy)]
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
        let next_z1 = self.coeffs.b1 * x - self.coeffs.a1 * y + self.z2;
        let next_z2 = self.coeffs.b2 * x - self.coeffs.a2 * y;
        self.z1 = if math::fabs_f64(next_z1) < DENORMAL_THRESHOLD {
            0.0
        } else {
            next_z1
        };
        self.z2 = if math::fabs_f64(next_z2) < DENORMAL_THRESHOLD {
            0.0
        } else {
            next_z2
        };
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct FixedDelayLine {
    buffer: [f32; MAX_LOOKAHEAD_SAMPLES + 1],
    write_index: usize,
}

impl FixedDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_LOOKAHEAD_SAMPLES + 1],
            write_index: 0,
        }
    }

    fn reset(&mut self) {
        let mut idx = 0usize;
        while idx < self.buffer.len() {
            self.buffer[idx] = 0.0;
            idx += 1;
        }
        self.write_index = 0;
    }

    fn push_and_read(&mut self, input: f32, delay_samples: usize) -> f32 {
        let len = self.buffer.len();
        let clamped_delay = if delay_samples >= len {
            len - 1
        } else {
            delay_samples
        };
        self.buffer[self.write_index] = input;
        let read_index = (self.write_index + len - clamped_delay) % len;
        let out = self.buffer[read_index];
        self.write_index = (self.write_index + 1) % len;
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    det_primary: BiquadState,
    det_secondary: BiquadState,
    det_body: BiquadState,
    split_lp_a: BiquadState,
    split_lp_b: BiquadState,
    dynamic_bell: BiquadState,
    delay: FixedDelayLine,
    sibilance_env: f64,
    body_env: f64,
    smoothed_gr_db: f64,
    hold_counter: usize,
    last_bell_gr_db: f64,
}

impl ChannelState {
    fn new() -> Self {
        let id = BiquadCoeffs::identity();
        Self {
            det_primary: BiquadState::new(id),
            det_secondary: BiquadState::new(id),
            det_body: BiquadState::new(id),
            split_lp_a: BiquadState::new(id),
            split_lp_b: BiquadState::new(id),
            dynamic_bell: BiquadState::new(id),
            delay: FixedDelayLine::new(),
            sibilance_env: 0.0,
            body_env: 0.0,
            smoothed_gr_db: 0.0,
            hold_counter: 0,
            last_bell_gr_db: 0.0,
        }
    }

    fn configure(&mut self, config: &DeEsserConfig) {
        let sr = config.sample_rate_hz as f64;
        let primary_f = config.target_freq_hz as f64;
        let secondary_f = config.secondary_formant_hz as f64;
        let q = config.q as f64;

        let primary_coeffs = match config.detector_mode {
            DetectorFilterMode::BandPass | DetectorFilterMode::DualFormant => {
                BiquadCoeffs::band_pass(sr, primary_f, q)
            }
            DetectorFilterMode::HighPass => BiquadCoeffs::high_pass(sr, primary_f, q.min(2.0)),
        };
        self.det_primary.set_coeffs(primary_coeffs);
        self.det_secondary
            .set_coeffs(BiquadCoeffs::band_pass(sr, secondary_f, q));
        self.det_body.set_coeffs(BiquadCoeffs::low_pass(
            sr,
            (primary_f * 0.42).max(200.0),
            0.707_106_78,
        ));
        let split_freq = (primary_f * 0.65).max(800.0);
        let lp_coeffs = BiquadCoeffs::low_pass(sr, split_freq, 0.707_106_78);
        self.split_lp_a.set_coeffs(lp_coeffs);
        self.split_lp_b.set_coeffs(lp_coeffs);
        self.dynamic_bell.set_coeffs(BiquadCoeffs::peaking_eq(
            sr,
            primary_f,
            q,
            -self.smoothed_gr_db,
        ));
    }

    fn reset(&mut self) {
        self.det_primary.reset();
        self.det_secondary.reset();
        self.det_body.reset();
        self.split_lp_a.reset();
        self.split_lp_b.reset();
        self.dynamic_bell.reset();
        self.delay.reset();
        self.sibilance_env = 0.0;
        self.body_env = 0.0;
        self.smoothed_gr_db = 0.0;
        self.hold_counter = 0;
        self.last_bell_gr_db = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct DynamicDeEsserSplit {
    config: DeEsserConfig,
    left: ChannelState,
    right: ChannelState,
    det_attack_coeff: f64,
    det_release_coeff: f64,
    gr_attack_coeff: f64,
    gr_release_coeff: f64,
    hold_samples: usize,
    makeup_lin: f64,
    telemetry: DeEsserTelemetry,
}

impl DynamicDeEsserSplit {
    pub fn new(config: DeEsserConfig) -> Result<Self, DeEsserError> {
        config.validate()?;
        let mut instance = Self {
            config,
            left: ChannelState::new(),
            right: ChannelState::new(),
            det_attack_coeff: 0.0,
            det_release_coeff: 0.0,
            gr_attack_coeff: 0.0,
            gr_release_coeff: 0.0,
            hold_samples: 0,
            makeup_lin: 1.0,
            telemetry: DeEsserTelemetry::empty(),
        };
        instance.recompute_coefficients();
        Ok(instance)
    }

    pub fn update_config(&mut self, config: DeEsserConfig) -> Result<(), DeEsserError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn config(&self) -> DeEsserConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        self.config.lookahead_samples
    }

    pub fn telemetry(&self) -> DeEsserTelemetry {
        self.telemetry
    }

    pub fn reset_peak_telemetry(&mut self) {
        self.telemetry.peak_reduction_db = 0.0;
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.telemetry = DeEsserTelemetry::empty();
    }

    fn recompute_coefficients(&mut self) {
        let sr = self.config.sample_rate_hz as f64;
        let det_att_s = 0.000_35;
        let det_rel_s = 0.018;
        self.det_attack_coeff = math::exp_f64(-1.0 / (det_att_s * sr));
        self.det_release_coeff = math::exp_f64(-1.0 / (det_rel_s * sr));

        let att_s = (self.config.attack_ms as f64) * 0.001;
        let rel_s = (self.config.release_ms as f64) * 0.001;
        self.gr_attack_coeff = math::exp_f64(-1.0 / (att_s * sr));
        self.gr_release_coeff = math::exp_f64(-1.0 / (rel_s * sr));
        self.hold_samples = ((self.config.hold_ms as f64) * 0.001 * sr) as usize;
        self.makeup_lin = math::db_to_lin(self.config.auto_makeup_db as f64);

        self.left.configure(&self.config);
        self.right.configure(&self.config);
    }

    fn compute_reduction_db(&self, detector_db: f64, body_db: f64) -> f64 {
        let threshold = self.config.threshold_db as f64;
        let ratio = self.config.ratio as f64;
        let slope = 1.0 - 1.0 / ratio;
        let max_red = self.config.max_reduction_db as f64;
        let sensitivity = self.config.formant_sensitivity as f64;
        let excess_over_body = detector_db - body_db;
        let formant_boost = if sensitivity > 0.0 && excess_over_body > -12.0 {
            math::clamp_f64((excess_over_body + 6.0) * 0.35 * sensitivity, 0.0, 9.0)
        } else {
            0.0
        };
        let effective_db = detector_db + formant_boost;
        let diff = effective_db - threshold;

        let raw_reduction = match self.config.knee_mode {
            KneeMode::Hard => {
                if diff > 0.0 {
                    diff * slope
                } else {
                    0.0
                }
            }
            KneeMode::Soft => {
                let knee = self.config.knee_width_db as f64;
                if knee <= 0.001 {
                    if diff > 0.0 { diff * slope } else { 0.0 }
                } else {
                    let half = knee * 0.5;
                    if diff <= -half {
                        0.0
                    } else if diff >= half {
                        diff * slope
                    } else {
                        let x = diff + half;
                        slope * (x * x) / (2.0 * knee)
                    }
                }
            }
        };
        math::clamp_f64(raw_reduction, 0.0, max_red)
    }

    fn detect_channel(
        ch: &mut ChannelState,
        sample: f64,
        detector_mode: DetectorFilterMode,
        det_attack_coeff: f64,
        det_release_coeff: f64,
    ) -> (f64, f64, f64) {
        let primary_sig = ch.det_primary.process(sample);
        let sidechain_sig = match detector_mode {
            DetectorFilterMode::BandPass | DetectorFilterMode::HighPass => primary_sig,
            DetectorFilterMode::DualFormant => {
                let secondary_sig = ch.det_secondary.process(sample);
                let p_abs = math::fabs_f64(primary_sig);
                let s_abs = math::fabs_f64(secondary_sig) * 0.85;
                if p_abs >= s_abs {
                    primary_sig
                } else {
                    secondary_sig * 0.85
                }
            }
        };
        let body_sig = ch.det_body.process(sample);
        let sib_sq = sidechain_sig * sidechain_sig;
        let body_sq = body_sig * body_sig;
        let sib_c = if sib_sq > ch.sibilance_env {
            det_attack_coeff
        } else {
            det_release_coeff
        };
        let body_c = if body_sq > ch.body_env {
            det_attack_coeff
        } else {
            det_release_coeff
        };
        ch.sibilance_env = sib_c * ch.sibilance_env + (1.0 - sib_c) * sib_sq;
        ch.body_env = body_c * ch.body_env + (1.0 - body_c) * body_sq;
        if ch.sibilance_env < DENORMAL_THRESHOLD {
            ch.sibilance_env = 0.0;
        }
        if ch.body_env < DENORMAL_THRESHOLD {
            ch.body_env = 0.0;
        }
        let sib_rms = math::sqrt_f64(ch.sibilance_env);
        let body_rms = math::sqrt_f64(ch.body_env);
        (sidechain_sig, sib_rms, body_rms)
    }

    fn smooth_gr(
        ch: &mut ChannelState,
        target_gr_db: f64,
        gr_attack_coeff: f64,
        gr_release_coeff: f64,
        hold_samples: usize,
    ) -> f64 {
        if target_gr_db > ch.smoothed_gr_db {
            ch.smoothed_gr_db =
                gr_attack_coeff * ch.smoothed_gr_db + (1.0 - gr_attack_coeff) * target_gr_db;
            ch.hold_counter = hold_samples;
        } else if ch.hold_counter > 0 {
            ch.hold_counter -= 1;
        } else {
            ch.smoothed_gr_db =
                gr_release_coeff * ch.smoothed_gr_db + (1.0 - gr_release_coeff) * target_gr_db;
        }
        if ch.smoothed_gr_db < 1.0e-6 {
            ch.smoothed_gr_db = 0.0;
        }
        ch.smoothed_gr_db
    }

    fn apply_channel(
        ch: &mut ChannelState,
        dry_delayed: f64,
        sidechain_sig: f64,
        gr_db: f64,
        config: &DeEsserConfig,
        makeup_lin: f64,
    ) -> f32 {
        let gr_lin = math::db_to_lin(-gr_db);
        let wet = match config.mode {
            DeEsserMode::SplitBand => {
                let low_stage = ch.split_lp_a.process(dry_delayed);
                let low_band = ch.split_lp_b.process(low_stage);
                let high_band = dry_delayed - low_band;
                low_band + high_band * gr_lin
            }
            DeEsserMode::Wideband => dry_delayed * gr_lin,
            DeEsserMode::DynamicBell => {
                if math::fabs_f64(gr_db - ch.last_bell_gr_db) > 0.05 {
                    let sr = config.sample_rate_hz as f64;
                    ch.dynamic_bell.set_coeffs(BiquadCoeffs::peaking_eq(
                        sr,
                        config.target_freq_hz as f64,
                        config.q as f64,
                        -gr_db,
                    ));
                    ch.last_bell_gr_db = gr_db;
                }
                ch.dynamic_bell.process(dry_delayed)
            }
        };

        let out = match config.listen_mode {
            ListenMode::Output => wet * makeup_lin,
            ListenMode::DetectorDelta => dry_delayed - wet,
            ListenMode::Sidechain => sidechain_sig,
        };
        if out.is_finite() { out as f32 } else { 0.0 }
    }

    pub fn process_mono(&mut self, input: f32) -> f32 {
        let clean = if input.is_finite() { input } else { 0.0 };
        let x = clean as f64;
        let (sc_sig, sib_rms, body_rms) = Self::detect_channel(
            &mut self.left,
            x,
            self.config.detector_mode,
            self.det_attack_coeff,
            self.det_release_coeff,
        );
        let det_db = math::lin_to_db(sib_rms, FLOOR_LINEAR, FLOOR_DB);
        let body_db = math::lin_to_db(body_rms, FLOOR_LINEAR, FLOOR_DB);
        let target_gr_db = self.compute_reduction_db(det_db, body_db);
        let gr_db = Self::smooth_gr(
            &mut self.left,
            target_gr_db,
            self.gr_attack_coeff,
            self.gr_release_coeff,
            self.hold_samples,
        );
        let dry_delayed = self
            .left
            .delay
            .push_and_read(clean, self.config.lookahead_samples) as f64;
        let out = Self::apply_channel(
            &mut self.left,
            dry_delayed,
            sc_sig,
            gr_db,
            &self.config,
            self.makeup_lin,
        );
        self.telemetry.current_reduction_db = gr_db as f32;
        if (gr_db as f32) > self.telemetry.peak_reduction_db {
            self.telemetry.peak_reduction_db = gr_db as f32;
        }
        self.telemetry.detector_level_db = det_db as f32;
        self.telemetry.body_level_db = body_db as f32;
        self.telemetry.active_frames += 1;
        self.telemetry.sibilance_triggered = gr_db > 0.25;
        out
    }

    pub fn process_stereo(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let clean_l = if left_in.is_finite() { left_in } else { 0.0 };
        let clean_r = if right_in.is_finite() { right_in } else { 0.0 };
        let (sc_l, sib_l, body_l) = Self::detect_channel(
            &mut self.left,
            clean_l as f64,
            self.config.detector_mode,
            self.det_attack_coeff,
            self.det_release_coeff,
        );
        let (sc_r, sib_r, body_r) = Self::detect_channel(
            &mut self.right,
            clean_r as f64,
            self.config.detector_mode,
            self.det_attack_coeff,
            self.det_release_coeff,
        );
        let det_db_l = math::lin_to_db(sib_l, FLOOR_LINEAR, FLOOR_DB);
        let body_db_l = math::lin_to_db(body_l, FLOOR_LINEAR, FLOOR_DB);
        let det_db_r = math::lin_to_db(sib_r, FLOOR_LINEAR, FLOOR_DB);
        let body_db_r = math::lin_to_db(body_r, FLOOR_LINEAR, FLOOR_DB);

        let raw_gr_l = self.compute_reduction_db(det_db_l, body_db_l);
        let raw_gr_r = self.compute_reduction_db(det_db_r, body_db_r);
        let max_gr = if raw_gr_l >= raw_gr_r {
            raw_gr_l
        } else {
            raw_gr_r
        };
        let link = self.config.stereo_link as f64;
        let linked_target_l = raw_gr_l * (1.0 - link) + max_gr * link;
        let linked_target_r = raw_gr_r * (1.0 - link) + max_gr * link;

        let gr_l = Self::smooth_gr(
            &mut self.left,
            linked_target_l,
            self.gr_attack_coeff,
            self.gr_release_coeff,
            self.hold_samples,
        );
        let gr_r = Self::smooth_gr(
            &mut self.right,
            linked_target_r,
            self.gr_attack_coeff,
            self.gr_release_coeff,
            self.hold_samples,
        );

        let dry_l = self
            .left
            .delay
            .push_and_read(clean_l, self.config.lookahead_samples) as f64;
        let dry_r = self
            .right
            .delay
            .push_and_read(clean_r, self.config.lookahead_samples) as f64;

        let out_l = Self::apply_channel(
            &mut self.left,
            dry_l,
            sc_l,
            gr_l,
            &self.config,
            self.makeup_lin,
        );
        let out_r = Self::apply_channel(
            &mut self.right,
            dry_r,
            sc_r,
            gr_r,
            &self.config,
            self.makeup_lin,
        );

        let cur_gr = if gr_l >= gr_r { gr_l } else { gr_r } as f32;
        self.telemetry.current_reduction_db = cur_gr;
        if cur_gr > self.telemetry.peak_reduction_db {
            self.telemetry.peak_reduction_db = cur_gr;
        }
        self.telemetry.detector_level_db = if det_db_l >= det_db_r {
            det_db_l
        } else {
            det_db_r
        } as f32;
        self.telemetry.body_level_db = if body_db_l >= body_db_r {
            body_db_l
        } else {
            body_db_r
        } as f32;
        self.telemetry.active_frames += 1;
        self.telemetry.sibilance_triggered = cur_gr > 0.25;
        (out_l, out_r)
    }

    pub fn process_block_mono(&mut self, samples: &mut [f32]) -> Result<(), DeEsserError> {
        let mut idx = 0usize;
        while idx < samples.len() {
            if !samples[idx].is_finite() {
                return Err(DeEsserError::NonFiniteInput);
            }
            idx += 1;
        }
        idx = 0;
        while idx < samples.len() {
            samples[idx] = self.process_mono(samples[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DeEsserError> {
        if left.len() != right.len() {
            return Err(DeEsserError::ChannelCountMismatch);
        }
        let mut idx = 0usize;
        while idx < left.len() {
            if !left[idx].is_finite() || !right[idx].is_finite() {
                return Err(DeEsserError::NonFiniteInput);
            }
            idx += 1;
        }
        idx = 0;
        while idx < left.len() {
            let (ol, or) = self.process_stereo(left[idx], right[idx]);
            left[idx] = ol;
            right[idx] = or;
            idx += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
