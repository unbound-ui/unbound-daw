use core::fmt;

const PI: f64 = core::f64::consts::PI;
const DENORMAL_THRESHOLD_F64: f64 = 1.0e-24;
const EPS_DB: f64 = 1.0e-12;
const MIN_DB: f64 = -120.0;

#[inline]
fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

#[inline]
fn sanitize_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        x
    }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn clamp_f64(x: f64, min: f64, max: f64) -> f64 {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = x;
    if y < 1.0 {
        y = 1.0;
    }
    let mut i = 0;
    while i < 24 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if x > 700.0 {
        return f64::MAX;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k = (x / core::f64::consts::LN_2) as i32;
    let r = x - (k as f64) * core::f64::consts::LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 20 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let mut result = sum;
    if k > 0 {
        let mut i = 0;
        while i < k {
            result *= 2.0;
            i += 1;
        }
    } else if k < 0 {
        let mut i = 0;
        while i < -k {
            result *= 0.5;
            i += 1;
        }
    }
    result
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -1000.0;
    }
    let mut m = x;
    let mut k = 0i32;
    while m >= 2.0 {
        m *= 0.5;
        k += 1;
    }
    while m < 0.5 {
        m *= 2.0;
        k -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = term;
    let mut n = 3;
    while n <= 27 {
        term *= t2;
        sum += term / (n as f64);
        n += 2;
    }
    2.0 * sum + (k as f64) * core::f64::consts::LN_2
}

#[inline]
fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * core::f64::consts::LN_10)
}

#[inline]
fn db_to_lin_f64(db: f64) -> f64 {
    if db <= MIN_DB {
        0.0
    } else {
        pow10_f64(db * 0.05)
    }
}

#[inline]
fn lin_to_db_f64(lin: f64) -> f64 {
    let v = abs_f64(lin);
    if v <= EPS_DB {
        MIN_DB
    } else {
        20.0 * ln_f64(v) / core::f64::consts::LN_10
    }
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let two_pi = 2.0 * PI;
    let mut x = angle;
    let turns = (x / two_pi) as i64;
    x -= (turns as f64) * two_pi;
    while x > PI {
        x -= two_pi;
    }
    while x < -PI {
        x += two_pi;
    }
    let mut sign_s = 1.0;
    let mut sign_c = 1.0;
    if x > 0.5 * PI {
        x = PI - x;
        sign_c = -1.0;
    } else if x < -0.5 * PI {
        x = -PI - x;
        sign_c = -1.0;
    }
    if x < 0.0 {
        x = -x;
        sign_s = -1.0;
    }
    let x2 = x * x;
    let mut s_term = x;
    let mut s_sum = x;
    let mut c_term = 1.0;
    let mut c_sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        let a = (2 * n) as f64;
        let b = (2 * n + 1) as f64;
        c_term *= -x2 / ((a - 1.0) * a);
        c_sum += c_term;
        s_term *= -x2 / (a * b);
        s_sum += s_term;
        n += 1;
    }
    (s_sum * sign_s, c_sum * sign_c)
}

#[inline]
fn time_ms_to_coeff(sample_rate: f64, time_ms: f64) -> f64 {
    if sample_rate <= 0.0 || time_ms <= 0.0 {
        return 0.0;
    }
    let samples = sample_rate * (time_ms * 0.001);
    if samples <= 1.0 {
        0.0
    } else {
        exp_f64(-1.0 / samples)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeEsserMode {
    SplitBand,
    WideBand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThresholdMode {
    Absolute,
    Relative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListenMode {
    Output,
    Sidechain,
    Delta,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoLinkMode {
    Independent,
    LinkedMax,
    LinkedAverage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeEsserError {
    InvalidSampleRate,
    InvalidFrequency,
    InvalidQ,
    InvalidThresholdDb,
    InvalidRelativeOffsetDb,
    InvalidRangeDb,
    InvalidRatio,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidSidechainWindowMs,
    BufferLengthMismatch,
}

impl fmt::Display for DeEsserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率无效，必须为正的有限数值"),
            Self::InvalidFrequency => write!(f, "中心频率或分频点无效，必须位于安全频段内"),
            Self::InvalidQ => write!(f, "侧链品质因数 Q 无效，必须大于 0 且为有限数值"),
            Self::InvalidThresholdDb => write!(f, "绝对阈值无效，必须为 [-80, 0] dB 内的有限数值"),
            Self::InvalidRelativeOffsetDb => {
                write!(f, "相对阈值偏移无效，必须为 [-24, 24] dB 内的有限数值")
            }
            Self::InvalidRangeDb => write!(f, "最大衰减范围无效，必须为 [0, 48] dB 内的有限数值"),
            Self::InvalidRatio => write!(f, "压缩比无效，必须为 [1, 20] 内的有限数值"),
            Self::InvalidAttackMs => write!(f, "起音时间无效，必须为 [0.05, 50] ms 内的有限数值"),
            Self::InvalidReleaseMs => write!(f, "释放时间无效，必须为 [5, 500] ms 内的有限数值"),
            Self::InvalidSidechainWindowMs => {
                write!(f, "检波平滑时间无效，必须为 [0.5, 100] ms 内的有限数值")
            }
            Self::BufferLengthMismatch => write!(f, "左右声道缓冲区长度不一致"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeEsserConfig {
    pub sample_rate: f32,
    pub center_freq_hz: f32,
    pub sidechain_q: f32,
    pub split_freq_hz: f32,
    pub mode: DeEsserMode,
    pub threshold_mode: ThresholdMode,
    pub threshold_db: f32,
    pub relative_offset_db: f32,
    pub max_range_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub detector_smooth_ms: f32,
    pub listen_mode: ListenMode,
    pub stereo_link: StereoLinkMode,
    pub bypass: bool,
}

impl Default for DeEsserConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            center_freq_hz: 6_500.0,
            sidechain_q: 2.0,
            split_freq_hz: 4_000.0,
            mode: DeEsserMode::SplitBand,
            threshold_mode: ThresholdMode::Absolute,
            threshold_db: -24.0,
            relative_offset_db: -3.0,
            max_range_db: 18.0,
            ratio: 6.0,
            attack_ms: 1.0,
            release_ms: 60.0,
            detector_smooth_ms: 5.0,
            listen_mode: ListenMode::Output,
            stereo_link: StereoLinkMode::LinkedMax,
            bypass: false,
        }
    }
}

impl DeEsserConfig {
    pub fn validate(&self) -> Result<(), DeEsserError> {
        let sr = self.sample_rate as f64;
        if !sr.is_finite() || sr < 8_000.0 || sr > 384_000.0 {
            return Err(DeEsserError::InvalidSampleRate);
        }
        let nyquist_limit = sr * 0.45;
        let cf = self.center_freq_hz as f64;
        if !cf.is_finite() || cf < 1_000.0 || cf > nyquist_limit {
            return Err(DeEsserError::InvalidFrequency);
        }
        let sf = self.split_freq_hz as f64;
        if !sf.is_finite() || sf < 500.0 || sf > nyquist_limit {
            return Err(DeEsserError::InvalidFrequency);
        }
        let q = self.sidechain_q as f64;
        if !q.is_finite() || q < 0.25 || q > 20.0 {
            return Err(DeEsserError::InvalidQ);
        }
        let th = self.threshold_db as f64;
        if !th.is_finite() || th < -80.0 || th > 0.0 {
            return Err(DeEsserError::InvalidThresholdDb);
        }
        let rel = self.relative_offset_db as f64;
        if !rel.is_finite() || rel < -24.0 || rel > 24.0 {
            return Err(DeEsserError::InvalidRelativeOffsetDb);
        }
        let range = self.max_range_db as f64;
        if !range.is_finite() || range < 0.0 || range > 48.0 {
            return Err(DeEsserError::InvalidRangeDb);
        }
        let ratio = self.ratio as f64;
        if !ratio.is_finite() || ratio < 1.0 || ratio > 20.0 {
            return Err(DeEsserError::InvalidRatio);
        }
        let atk = self.attack_ms as f64;
        if !atk.is_finite() || atk < 0.05 || atk > 50.0 {
            return Err(DeEsserError::InvalidAttackMs);
        }
        let rel_ms = self.release_ms as f64;
        if !rel_ms.is_finite() || rel_ms < 5.0 || rel_ms > 500.0 {
            return Err(DeEsserError::InvalidReleaseMs);
        }
        let win = self.detector_smooth_ms as f64;
        if !win.is_finite() || win < 0.5 || win > 100.0 {
            return Err(DeEsserError::InvalidSidechainWindowMs);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeEsserTelemetry {
    pub reduction_db_left: f32,
    pub reduction_db_right: f32,
    pub sidechain_db_left: f32,
    pub sidechain_db_right: f32,
    pub reference_db_left: f32,
    pub reference_db_right: f32,
    pub active_reduction: bool,
}

impl Default for DeEsserTelemetry {
    fn default() -> Self {
        Self {
            reduction_db_left: 0.0,
            reduction_db_right: 0.0,
            sidechain_db_left: MIN_DB as f32,
            sidechain_db_right: MIN_DB as f32,
            reference_db_left: MIN_DB as f32,
            reference_db_right: MIN_DB as f32,
            active_reduction: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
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

    fn set_bandpass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.b1 = 0.0;
        self.b2 = -alpha / a0;
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn set_lowpass_butterworth(&mut self, sample_rate: f64, freq_hz: f64) {
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / sqrt_f64(2.0);
        let a0 = 1.0 + alpha;
        let one_minus_cos = 1.0 - cos_w0;
        self.b0 = (one_minus_cos * 0.5) / a0;
        self.b1 = one_minus_cos / a0;
        self.b2 = (one_minus_cos * 0.5) / a0;
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn set_highpass_butterworth(&mut self, sample_rate: f64, freq_hz: f64) {
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / sqrt_f64(2.0);
        let a0 = 1.0 + alpha;
        let one_plus_cos = 1.0 + cos_w0;
        self.b0 = (one_plus_cos * 0.5) / a0;
        self.b1 = -one_plus_cos / a0;
        self.b2 = (one_plus_cos * 0.5) / a0;
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let input = sanitize_f64(x);
        let out = self.b0 * input + self.z1;
        let z1_next = self.b1 * input - self.a1 * out + self.z2;
        let z2_next = self.b2 * input - self.a2 * out;
        self.z1 = sanitize_f64(z1_next);
        self.z2 = sanitize_f64(z2_next);
        sanitize_f64(out)
    }

    #[inline]
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
struct ChannelState {
    sidechain_bp: Biquad,
    split_lp1: Biquad,
    split_lp2: Biquad,
    split_hp1: Biquad,
    split_hp2: Biquad,
    sc_env_sq: f64,
    ref_env_sq: f64,
    gain_smooth: f64,
    last_sc_db: f64,
    last_ref_db: f64,
    last_red_db: f64,
}

impl ChannelState {
    fn new() -> Self {
        Self {
            sidechain_bp: Biquad::identity(),
            split_lp1: Biquad::identity(),
            split_lp2: Biquad::identity(),
            split_hp1: Biquad::identity(),
            split_hp2: Biquad::identity(),
            sc_env_sq: 0.0,
            ref_env_sq: 0.0,
            gain_smooth: 1.0,
            last_sc_db: MIN_DB,
            last_ref_db: MIN_DB,
            last_red_db: 0.0,
        }
    }

    fn update_filters(&mut self, cfg: &DeEsserConfig) {
        let sr = cfg.sample_rate as f64;
        self.sidechain_bp
            .set_bandpass(sr, cfg.center_freq_hz as f64, cfg.sidechain_q as f64);
        self.split_lp1
            .set_lowpass_butterworth(sr, cfg.split_freq_hz as f64);
        self.split_lp2
            .set_lowpass_butterworth(sr, cfg.split_freq_hz as f64);
        self.split_hp1
            .set_highpass_butterworth(sr, cfg.split_freq_hz as f64);
        self.split_hp2
            .set_highpass_butterworth(sr, cfg.split_freq_hz as f64);
    }

    fn reset(&mut self) {
        self.sidechain_bp.reset();
        self.split_lp1.reset();
        self.split_lp2.reset();
        self.split_hp1.reset();
        self.split_hp2.reset();
        self.sc_env_sq = 0.0;
        self.ref_env_sq = 0.0;
        self.gain_smooth = 1.0;
        self.last_sc_db = MIN_DB;
        self.last_ref_db = MIN_DB;
        self.last_red_db = 0.0;
    }
}

#[derive(Clone, Debug)]
pub struct SplitBandDeEsser {
    config: DeEsserConfig,
    left: ChannelState,
    right: ChannelState,
    det_coeff: f64,
    ref_coeff: f64,
    atk_coeff: f64,
    rel_coeff: f64,
    telemetry: DeEsserTelemetry,
}

impl SplitBandDeEsser {
    pub fn new(config: DeEsserConfig) -> Result<Self, DeEsserError> {
        config.validate()?;
        let mut proc = Self {
            config,
            left: ChannelState::new(),
            right: ChannelState::new(),
            det_coeff: 0.0,
            ref_coeff: 0.0,
            atk_coeff: 0.0,
            rel_coeff: 0.0,
            telemetry: DeEsserTelemetry::default(),
        };
        proc.recompute_coefficients();
        Ok(proc)
    }

    pub fn default_48k() -> Self {
        let config = DeEsserConfig::default();
        let mut proc = Self {
            config,
            left: ChannelState::new(),
            right: ChannelState::new(),
            det_coeff: 0.0,
            ref_coeff: 0.0,
            atk_coeff: 0.0,
            rel_coeff: 0.0,
            telemetry: DeEsserTelemetry::default(),
        };
        proc.recompute_coefficients();
        proc
    }

    pub fn set_config(&mut self, config: DeEsserConfig) -> Result<(), DeEsserError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    #[inline]
    pub fn config(&self) -> DeEsserConfig {
        self.config
    }

    #[inline]
    pub fn telemetry(&self) -> DeEsserTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.telemetry = DeEsserTelemetry::default();
    }

    fn recompute_coefficients(&mut self) {
        let sr = self.config.sample_rate as f64;
        self.det_coeff = time_ms_to_coeff(sr, self.config.detector_smooth_ms as f64);
        self.ref_coeff = time_ms_to_coeff(sr, 40.0);
        self.atk_coeff = time_ms_to_coeff(sr, self.config.attack_ms as f64);
        self.rel_coeff = time_ms_to_coeff(sr, self.config.release_ms as f64);
        self.left.update_filters(&self.config);
        self.right.update_filters(&self.config);
    }

    #[inline]
    fn compute_target_gain(cfg: &DeEsserConfig, sc_db: f64, ref_db: f64) -> (f64, f64) {
        let threshold_db = match cfg.threshold_mode {
            ThresholdMode::Absolute => cfg.threshold_db as f64,
            ThresholdMode::Relative => {
                let effective = ref_db + cfg.relative_offset_db as f64;
                clamp_f64(effective, -80.0, 0.0)
            }
        };
        let over_db = sc_db - threshold_db;
        if over_db <= 0.0 {
            return (1.0, 0.0);
        }
        let ratio = cfg.ratio as f64;
        let reduction_db = clamp_f64(over_db * (1.0 - 1.0 / ratio), 0.0, cfg.max_range_db as f64);
        (db_to_lin_f64(-reduction_db), reduction_db)
    }

    #[inline]
    fn update_detector(
        ch: &mut ChannelState,
        x: f64,
        det_coeff: f64,
        ref_coeff: f64,
    ) -> (f64, f64, f64) {
        let sc = ch.sidechain_bp.process(x);
        ch.sc_env_sq = sanitize_f64(det_coeff * ch.sc_env_sq + (1.0 - det_coeff) * (sc * sc));
        ch.ref_env_sq = sanitize_f64(ref_coeff * ch.ref_env_sq + (1.0 - ref_coeff) * (x * x));
        let sc_db = lin_to_db_f64(sqrt_f64(ch.sc_env_sq));
        let ref_db = lin_to_db_f64(sqrt_f64(ch.ref_env_sq));
        ch.last_sc_db = sc_db;
        ch.last_ref_db = ref_db;
        (sc, sc_db, ref_db)
    }

    #[inline]
    fn smooth_gain(&self, current: f64, target: f64) -> f64 {
        let coeff = if target < current {
            self.atk_coeff
        } else {
            self.rel_coeff
        };
        sanitize_f64(coeff * current + (1.0 - coeff) * target)
    }

    #[inline]
    fn apply_processing(
        cfg: &DeEsserConfig,
        ch: &mut ChannelState,
        x: f64,
        sc: f64,
        gain: f64,
    ) -> f64 {
        let processed = match cfg.mode {
            DeEsserMode::WideBand => x * gain,
            DeEsserMode::SplitBand => {
                let low = ch.split_lp2.process(ch.split_lp1.process(x));
                let high = ch.split_hp2.process(ch.split_hp1.process(x));
                low + high * gain
            }
        };
        let out = match cfg.listen_mode {
            ListenMode::Output => processed,
            ListenMode::Sidechain => sc,
            ListenMode::Delta => x - processed,
        };
        sanitize_f64(out)
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let x = sanitize_f32(input) as f64;
        if self.config.bypass {
            self.telemetry.reduction_db_left = 0.0;
            self.telemetry.reduction_db_right = 0.0;
            self.telemetry.active_reduction = false;
            return sanitize_f32(x as f32);
        }
        let (sc, sc_db, ref_db) =
            Self::update_detector(&mut self.left, x, self.det_coeff, self.ref_coeff);
        let (target_gain, _) = Self::compute_target_gain(&self.config, sc_db, ref_db);
        let smooth = self.smooth_gain(self.left.gain_smooth, target_gain);
        self.left.gain_smooth = smooth;
        let red_db = -lin_to_db_f64(smooth);
        self.left.last_red_db = if red_db > 0.0 { red_db } else { 0.0 };
        let out = Self::apply_processing(&self.config, &mut self.left, x, sc, smooth);
        self.telemetry = DeEsserTelemetry {
            reduction_db_left: self.left.last_red_db as f32,
            reduction_db_right: 0.0,
            sidechain_db_left: sc_db as f32,
            sidechain_db_right: MIN_DB as f32,
            reference_db_left: ref_db as f32,
            reference_db_right: MIN_DB as f32,
            active_reduction: self.left.last_red_db > 0.1,
        };
        sanitize_f32(out as f32)
    }

    pub fn process_frame_stereo(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let xl = sanitize_f32(left_in) as f64;
        let xr = sanitize_f32(right_in) as f64;
        if self.config.bypass {
            self.telemetry.reduction_db_left = 0.0;
            self.telemetry.reduction_db_right = 0.0;
            self.telemetry.active_reduction = false;
            return (sanitize_f32(xl as f32), sanitize_f32(xr as f32));
        }
        let (sc_l, sc_db_l, ref_db_l) =
            Self::update_detector(&mut self.left, xl, self.det_coeff, self.ref_coeff);
        let (sc_r, sc_db_r, ref_db_r) =
            Self::update_detector(&mut self.right, xr, self.det_coeff, self.ref_coeff);
        let (target_l, target_r) = match self.config.stereo_link {
            StereoLinkMode::Independent => {
                let (gl, _) = Self::compute_target_gain(&self.config, sc_db_l, ref_db_l);
                let (gr, _) = Self::compute_target_gain(&self.config, sc_db_r, ref_db_r);
                (gl, gr)
            }
            StereoLinkMode::LinkedMax => {
                let sc_link = max_f64(sc_db_l, sc_db_r);
                let ref_link = max_f64(ref_db_l, ref_db_r);
                let (g, _) = Self::compute_target_gain(&self.config, sc_link, ref_link);
                (g, g)
            }
            StereoLinkMode::LinkedAverage => {
                let sc_link = 0.5 * (sc_db_l + sc_db_r);
                let ref_link = 0.5 * (ref_db_l + ref_db_r);
                let (g, _) = Self::compute_target_gain(&self.config, sc_link, ref_link);
                (g, g)
            }
        };
        let gain_l = self.smooth_gain(self.left.gain_smooth, target_l);
        let gain_r = self.smooth_gain(self.right.gain_smooth, target_r);
        self.left.gain_smooth = gain_l;
        self.right.gain_smooth = gain_r;
        let red_l = -lin_to_db_f64(gain_l);
        let red_r = -lin_to_db_f64(gain_r);
        self.left.last_red_db = if red_l > 0.0 { red_l } else { 0.0 };
        self.right.last_red_db = if red_r > 0.0 { red_r } else { 0.0 };
        let out_l = Self::apply_processing(&self.config, &mut self.left, xl, sc_l, gain_l);
        let out_r = Self::apply_processing(&self.config, &mut self.right, xr, sc_r, gain_r);
        self.telemetry = DeEsserTelemetry {
            reduction_db_left: self.left.last_red_db as f32,
            reduction_db_right: self.right.last_red_db as f32,
            sidechain_db_left: sc_db_l as f32,
            sidechain_db_right: sc_db_r as f32,
            reference_db_left: ref_db_l as f32,
            reference_db_right: ref_db_r as f32,
            active_reduction: self.left.last_red_db > 0.1 || self.right.last_red_db > 0.1,
        };
        (sanitize_f32(out_l as f32), sanitize_f32(out_r as f32))
    }

    pub fn process_block_mono(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            *s = self.process_sample_mono(*s);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DeEsserError> {
        if left.len() != right.len() {
            return Err(DeEsserError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_frame_stereo(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }
}
