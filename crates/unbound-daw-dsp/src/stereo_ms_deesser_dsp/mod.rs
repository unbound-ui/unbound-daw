use core::error::Error;
use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const EPS_LINEAR: f64 = 1.0e-12;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CENTER_HZ: f32 = 1_000.0;
const MAX_CENTER_HZ: f32 = 16_000.0;
const MIN_CROSSOVER_HZ: f32 = 1_500.0;
const MAX_CROSSOVER_HZ: f32 = 16_000.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_Q: f32 = 0.3;
const MAX_Q: f32 = 10.0;
const MIN_THRESHOLD_DB: f32 = -60.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_REDUCTION_DB: f32 = 0.0;
const MAX_REDUCTION_DB: f32 = 24.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 20.0;
const MIN_KNEE_DB: f32 = 0.0;
const MAX_KNEE_DB: f32 = 12.0;
const MIN_ATTACK_MS: f32 = 0.1;
const MAX_ATTACK_MS: f32 = 50.0;
const MIN_RELEASE_MS: f32 = 5.0;
const MAX_RELEASE_MS: f32 = 500.0;
const MIN_TILT_DB: f32 = -12.0;
const MAX_TILT_DB: f32 = 12.0;
const MIN_TRIM_DB: f32 = -24.0;
const MAX_TRIM_DB: f32 = 24.0;

#[inline]
fn clamp_f64(value: f64, lo: f64, hi: f64) -> f64 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

#[inline]
fn clamp_f32(value: f32, lo: f32, hi: f32) -> f32 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

#[inline]
fn sanitize_sample(value: f32) -> f64 {
    let v = value as f64;
    if v.is_finite() {
        clamp_f64(v, -16.0, 16.0)
    } else {
        0.0
    }
}

#[inline]
fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[inline]
fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

#[inline]
pub fn sqrt_f64(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    let mut x = value;
    let mut scale = 1.0_f64;
    while x > 4.0 {
        x *= 0.25;
        scale *= 2.0;
    }
    while x < 0.25 {
        x *= 4.0;
        scale *= 0.5;
    }
    let mut guess = 0.5 * (x + 1.0);
    for _ in 0..8 {
        guess = 0.5 * (guess + x / guess);
    }
    guess * scale
}

#[inline]
fn wrap_pi(mut x: f64) -> f64 {
    let turns = (x / TAU) as i64;
    x -= (turns as f64) * TAU;
    if x > PI {
        x -= TAU;
    } else if x < -PI {
        x += TAU;
    }
    x
}

#[inline]
pub fn sin_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let mut r = wrap_pi(x);
    let mut sign = 1.0_f64;
    if r < 0.0 {
        r = -r;
        sign = -1.0;
    }
    if r > PI * 0.5 {
        r = PI - r;
    }
    let x2 = r * r;
    let poly = 1.0
        + x2 * (-1.0 / 6.0
            + x2 * (1.0 / 120.0
                + x2 * (-1.0 / 5_040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0))));
    sign * r * poly
}

#[inline]
pub fn cos_f64(x: f64) -> f64 {
    sin_f64(x + PI * 0.5)
}

#[inline]
pub fn tan_f64(x: f64) -> f64 {
    let c = cos_f64(x);
    let s = sin_f64(x);
    if abs_f64(c) < 1.0e-9 {
        if s >= 0.0 { 1.0e9 } else { -1.0e9 }
    } else {
        s / c
    }
}

#[inline]
pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0e30 } else { 0.0 };
    }
    let clamped = clamp_f64(x, -80.0, 80.0);
    let k_float = clamped / LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i32
    } else {
        (k_float - 0.5) as i32
    };
    let r = clamped - (k as f64) * LN_2;
    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    for i in 1..=14 {
        term *= r / (i as f64);
        sum += term;
    }
    let mut pow2 = 1.0_f64;
    if k >= 0 {
        for _ in 0..k {
            pow2 *= 2.0;
        }
    } else {
        for _ in 0..(-k) {
            pow2 *= 0.5;
        }
    }
    sum * pow2
}

#[inline]
pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -27.631_021_115_928_547;
    }
    let mut m = x;
    let mut k = 0_i32;
    while m >= 2.0 {
        m *= 0.5;
        k += 1;
    }
    while m < 0.5 {
        m *= 2.0;
        k -= 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut term = u;
    let mut sum = u;
    for n in 1..=12 {
        term *= u2;
        sum += term / ((2 * n + 1) as f64);
    }
    2.0 * sum + (k as f64) * LN_2
}

#[inline]
pub fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

#[inline]
pub fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db / 20.0)
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    20.0 * log10_f64(max_f64(linear, EPS_LINEAR))
}

#[inline]
pub fn encode_ms(left: f64, right: f64) -> (f64, f64) {
    ((left + right) * INV_SQRT_2, (left - right) * INV_SQRT_2)
}

#[inline]
pub fn decode_ms(mid: f64, side: f64) -> (f64, f64) {
    ((mid + side) * INV_SQRT_2, (mid - side) * INV_SQRT_2)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsDeesserError {
    InvalidSampleRate,
    InvalidCenterFrequency,
    InvalidQ,
    InvalidThreshold,
    InvalidMaxReduction,
    InvalidRatio,
    InvalidKnee,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidShelfDampingSlope,
    InvalidLookaheadRatio,
    InvalidStereoLink,
    InvalidTiltDb,
    InvalidMix,
    InvalidOutputTrimDb,
    InvalidCrossoverFrequency,
    MismatchedBufferLengths,
}

impl MsDeesserError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 Hz 之间且为有限值",
            Self::InvalidCenterFrequency => {
                "中心检测频率无效，必须在 1000 至 16000 Hz 之间且低于奈奎斯特频率的 0.45 倍"
            }
            Self::InvalidQ => "滤波器品质因数无效，必须在 0.3 至 10.0 之间且为有限值",
            Self::InvalidThreshold => "门限电平无效，必须在 -60.0 至 0.0 dB 之间且为有限值",
            Self::InvalidMaxReduction => "最大衰减量无效，必须在 0.0 至 24.0 dB 之间且为有限值",
            Self::InvalidRatio => "压缩比率无效，必须在 1.0 至 20.0 之间且为有限值",
            Self::InvalidKnee => "软拐点宽度无效，必须在 0.0 至 12.0 dB 之间且为有限值",
            Self::InvalidAttackMs => "起音时间无效，必须在 0.1 至 50.0 毫秒之间且为有限值",
            Self::InvalidReleaseMs => "释放时间无效，必须在 5.0 至 500.0 毫秒之间且为有限值",
            Self::InvalidShelfDampingSlope => "高频阻尼斜率无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidLookaheadRatio => "前瞻权重无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidStereoLink => "中侧联动系数无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidTiltDb => "中侧倾斜增益无效，必须在 -12.0 至 12.0 dB 之间且为有限值",
            Self::InvalidMix => "干湿混合比例无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidOutputTrimDb => "输出微调增益无效，必须在 -24.0 至 24.0 dB 之间且为有限值",
            Self::InvalidCrossoverFrequency => {
                "分频阻尼频率无效，必须在 1500 至 16000 Hz 之间且低于奈奎斯特频率的 0.45 倍"
            }
            Self::MismatchedBufferLengths => "左右声道缓冲区长度不一致，无法执行立体声中侧处理",
        }
    }
}

impl fmt::Display for MsDeesserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for MsDeesserError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsDeesserMode {
    Wideband,
    SplitBand,
    DynamicShelf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionTarget {
    MidOnly,
    SideOnly,
    IndependentMs,
    LinkedMs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditionMode {
    Normal,
    MidDelta,
    SideDelta,
    MidSidechain,
    SideSidechain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandConfig {
    pub enabled: bool,
    pub center_hz: f32,
    pub q: f32,
    pub threshold_db: f32,
    pub max_reduction_db: f32,
    pub ratio: f32,
    pub knee_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub shelf_damping_slope: f32,
    pub lookahead_ratio: f32,
}

impl Default for BandConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            center_hz: 6_500.0,
            q: 2.2,
            threshold_db: -24.0,
            max_reduction_db: 9.0,
            ratio: 4.5,
            knee_db: 3.0,
            attack_ms: 1.5,
            release_ms: 65.0,
            shelf_damping_slope: 0.45,
            lookahead_ratio: 0.25,
        }
    }
}

impl BandConfig {
    pub fn validate(&self, sample_rate_hz: f32) -> Result<(), MsDeesserError> {
        let max_nyq = (sample_rate_hz as f64) * MAX_NYQUIST_RATIO;
        if !self.center_hz.is_finite()
            || self.center_hz < MIN_CENTER_HZ
            || self.center_hz > MAX_CENTER_HZ
            || (self.center_hz as f64) >= max_nyq
        {
            return Err(MsDeesserError::InvalidCenterFrequency);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(MsDeesserError::InvalidQ);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(MsDeesserError::InvalidThreshold);
        }
        if !self.max_reduction_db.is_finite()
            || self.max_reduction_db < MIN_REDUCTION_DB
            || self.max_reduction_db > MAX_REDUCTION_DB
        {
            return Err(MsDeesserError::InvalidMaxReduction);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(MsDeesserError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB {
            return Err(MsDeesserError::InvalidKnee);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(MsDeesserError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(MsDeesserError::InvalidReleaseMs);
        }
        if !self.shelf_damping_slope.is_finite()
            || self.shelf_damping_slope < 0.0
            || self.shelf_damping_slope > 1.0
        {
            return Err(MsDeesserError::InvalidShelfDampingSlope);
        }
        if !self.lookahead_ratio.is_finite()
            || self.lookahead_ratio < 0.0
            || self.lookahead_ratio > 1.0
        {
            return Err(MsDeesserError::InvalidLookaheadRatio);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MsDeesserParams {
    pub sample_rate_hz: f32,
    pub mode: MsDeesserMode,
    pub target: DetectionTarget,
    pub audition: AuditionMode,
    pub mid_band: BandConfig,
    pub side_band: BandConfig,
    pub stereo_link: f32,
    pub mid_side_tilt_db: f32,
    pub mix: f32,
    pub bypass: bool,
    pub output_trim_db: f32,
    pub damping_crossover_hz: f32,
}

impl Default for MsDeesserParams {
    fn default() -> Self {
        let mid_band = BandConfig::default();
        let side_band = BandConfig {
            enabled: true,
            center_hz: 7_500.0,
            q: 1.8,
            threshold_db: -26.0,
            max_reduction_db: 7.5,
            ratio: 3.5,
            knee_db: 4.0,
            attack_ms: 2.0,
            release_ms: 80.0,
            shelf_damping_slope: 0.55,
            lookahead_ratio: 0.2,
        };
        Self {
            sample_rate_hz: 48_000.0,
            mode: MsDeesserMode::DynamicShelf,
            target: DetectionTarget::IndependentMs,
            audition: AuditionMode::Normal,
            mid_band,
            side_band,
            stereo_link: 0.35,
            mid_side_tilt_db: 0.0,
            mix: 1.0,
            bypass: false,
            output_trim_db: 0.0,
            damping_crossover_hz: 5_200.0,
        }
    }
}

impl MsDeesserParams {
    pub fn validate(&self) -> Result<(), MsDeesserError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(MsDeesserError::InvalidSampleRate);
        }
        let max_nyq = (self.sample_rate_hz as f64) * MAX_NYQUIST_RATIO;
        if !self.damping_crossover_hz.is_finite()
            || self.damping_crossover_hz < MIN_CROSSOVER_HZ
            || self.damping_crossover_hz > MAX_CROSSOVER_HZ
            || (self.damping_crossover_hz as f64) >= max_nyq
        {
            return Err(MsDeesserError::InvalidCrossoverFrequency);
        }
        self.mid_band.validate(self.sample_rate_hz)?;
        self.side_band.validate(self.sample_rate_hz)?;
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(MsDeesserError::InvalidStereoLink);
        }
        if !self.mid_side_tilt_db.is_finite()
            || self.mid_side_tilt_db < MIN_TILT_DB
            || self.mid_side_tilt_db > MAX_TILT_DB
        {
            return Err(MsDeesserError::InvalidTiltDb);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(MsDeesserError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(MsDeesserError::InvalidOutputTrimDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MsDeesserTelemetry {
    pub mid_gr_db: f32,
    pub side_gr_db: f32,
    pub mid_peak_gr_db: f32,
    pub side_peak_gr_db: f32,
    pub mid_damping_db: f32,
    pub side_damping_db: f32,
    pub mid_detector_db: f32,
    pub side_detector_db: f32,
    pub correlation: f32,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy)]
struct SvfFilter {
    ic1eq: f64,
    ic2eq: f64,
    g: f64,
    k: f64,
    a1: f64,
    a2: f64,
    a3: f64,
}

impl SvfFilter {
    fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
            g: 0.0,
            k: 1.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
        }
    }

    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    fn set_coeffs(&mut self, sample_rate_hz: f64, cutoff_hz: f64, q: f64) {
        let fc = clamp_f64(cutoff_hz, 20.0, sample_rate_hz * MAX_NYQUIST_RATIO);
        let q_safe = clamp_f64(q, 0.25, 16.0);
        let g = tan_f64(PI * fc / sample_rate_hz);
        let k = 1.0 / q_safe;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        self.g = g;
        self.k = k;
        self.a1 = a1;
        self.a2 = a2;
        self.a3 = a3;
    }

    #[inline]
    fn tick(&mut self, input: f64) -> (f64, f64, f64) {
        let v3 = input - self.ic2eq;
        let v1 = self.a1 * self.ic1eq + self.a2 * v3;
        let v2 = self.ic2eq + self.a2 * self.ic1eq + self.a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        let lp = v2;
        let bp = v1;
        let hp = input - self.k * v1 - v2;
        (lp, bp, hp)
    }
}

#[derive(Debug, Clone, Copy)]
struct DynamicShelfFilter {
    ic1eq: f64,
    ic2eq: f64,
}

impl DynamicShelfFilter {
    fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    fn process(
        &mut self,
        input: f64,
        sample_rate_hz: f64,
        cutoff_hz: f64,
        q: f64,
        gain_db: f64,
    ) -> f64 {
        let fc = clamp_f64(cutoff_hz, 200.0, sample_rate_hz * MAX_NYQUIST_RATIO);
        let q_safe = clamp_f64(q, 0.3, 4.0);
        let a = pow10_f64(clamp_f64(gain_db, -24.0, 0.0) / 40.0);
        let g = tan_f64(PI * fc / sample_rate_hz) * sqrt_f64(a);
        let k = 1.0 / q_safe;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let m0 = a * a;
        let m1 = k * (1.0 - a) * a;
        let m2 = 1.0 - a * a;
        let v3 = input - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        m0 * input + m1 * v1 + m2 * v2
    }
}

#[inline]
pub fn compute_gain_reduction_db(
    level_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
    max_reduction_db: f64,
) -> f64 {
    if ratio <= 1.0 || max_reduction_db <= 0.0 {
        return 0.0;
    }
    let slope = 1.0 - 1.0 / ratio;
    let diff = level_db - threshold_db;
    let half_knee = 0.5 * knee_db;
    let raw_reduction = if knee_db > 0.0 && diff > -half_knee && diff < half_knee {
        let x = diff + half_knee;
        slope * (x * x) / (2.0 * knee_db)
    } else if diff >= half_knee {
        slope * diff
    } else {
        0.0
    };
    -clamp_f64(raw_reduction, 0.0, max_reduction_db)
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmooth {
    current: f64,
}

impl OnePoleSmooth {
    fn new(initial: f64) -> Self {
        Self { current: initial }
    }

    fn reset(&mut self, value: f64) {
        self.current = value;
    }

    #[inline]
    fn tick(&mut self, target: f64, coeff: f64) -> f64 {
        self.current = target + coeff * (self.current - target);
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    detector_svf: SvfFilter,
    split_svf: SvfFilter,
    shelf: DynamicShelfFilter,
    env_fast: f64,
    env_rms_sq: f64,
    gr_db_smooth: f64,
    peak_gr_db: f64,
    last_detector_db: f64,
    last_damping_db: f64,
    last_sidechain: f64,
    attack_coeff: f64,
    release_coeff: f64,
    rms_coeff: f64,
}

impl ChannelState {
    fn new() -> Self {
        Self {
            detector_svf: SvfFilter::new(),
            split_svf: SvfFilter::new(),
            shelf: DynamicShelfFilter::new(),
            env_fast: 0.0,
            env_rms_sq: 0.0,
            gr_db_smooth: 0.0,
            peak_gr_db: 0.0,
            last_detector_db: -120.0,
            last_damping_db: 0.0,
            last_sidechain: 0.0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            rms_coeff: 0.0,
        }
    }

    fn reset(&mut self) {
        self.detector_svf.reset();
        self.split_svf.reset();
        self.shelf.reset();
        self.env_fast = 0.0;
        self.env_rms_sq = 0.0;
        self.gr_db_smooth = 0.0;
        self.peak_gr_db = 0.0;
        self.last_detector_db = -120.0;
        self.last_damping_db = 0.0;
        self.last_sidechain = 0.0;
    }

    fn update_coeffs(&mut self, sample_rate_hz: f64, band: &BandConfig, crossover_hz: f64) {
        self.detector_svf
            .set_coeffs(sample_rate_hz, band.center_hz as f64, band.q as f64);
        self.split_svf
            .set_coeffs(sample_rate_hz, crossover_hz, INV_SQRT_2);
        let attack_sec = max_f64((band.attack_ms as f64) * 0.001, 1.0e-5);
        let release_sec = max_f64((band.release_ms as f64) * 0.001, 1.0e-4);
        self.attack_coeff = exp_f64(-1.0 / (attack_sec * sample_rate_hz));
        self.release_coeff = exp_f64(-1.0 / (release_sec * sample_rate_hz));
        self.rms_coeff = exp_f64(-1.0 / (0.01 * sample_rate_hz));
    }

    #[inline]
    fn detect_level_db(&mut self, input: f64, band: &BandConfig) -> f64 {
        let (_, bp, hp) = self.detector_svf.tick(input);
        let lookahead_weight = band.lookahead_ratio as f64;
        let sc = (1.0 - lookahead_weight * 0.5) * bp + (lookahead_weight * 0.5) * hp;
        self.last_sidechain = sc;
        let abs_sc = abs_f64(sc);
        let coeff = if abs_sc > self.env_fast {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env_fast = abs_sc + coeff * (self.env_fast - abs_sc);
        self.env_rms_sq = sc * sc + self.rms_coeff * (self.env_rms_sq - sc * sc);
        let rms = sqrt_f64(max_f64(self.env_rms_sq, 0.0));
        let blend = max_f64(self.env_fast, rms * 1.15);
        let level_db = linear_to_db(blend);
        self.last_detector_db = level_db;
        level_db
    }

    #[inline]
    fn apply_reduction(
        &mut self,
        input: f64,
        gr_db: f64,
        mode: MsDeesserMode,
        band: &BandConfig,
        sample_rate_hz: f64,
        crossover_hz: f64,
    ) -> f64 {
        let smooth_coeff = if gr_db < self.gr_db_smooth {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.gr_db_smooth = gr_db + smooth_coeff * (self.gr_db_smooth - gr_db);
        let applied_gr = if band.enabled { self.gr_db_smooth } else { 0.0 };
        if applied_gr < self.peak_gr_db {
            self.peak_gr_db = applied_gr;
        }
        let damping_db = applied_gr * (band.shelf_damping_slope as f64);
        self.last_damping_db = damping_db;
        match mode {
            MsDeesserMode::Wideband => {
                let gain = db_to_linear(applied_gr);
                let wide = input * gain;
                if band.shelf_damping_slope > 0.0 && damping_db < -0.001 {
                    self.shelf
                        .process(wide, sample_rate_hz, crossover_hz, 0.707, damping_db)
                } else {
                    wide
                }
            }
            MsDeesserMode::SplitBand => {
                let (lp, _, hp) = self.split_svf.tick(input);
                let high_gain = db_to_linear(applied_gr);
                let damped_hp = hp * high_gain;
                let recombined = lp + damped_hp;
                if band.shelf_damping_slope > 0.0 && damping_db < -0.001 {
                    self.shelf.process(
                        recombined,
                        sample_rate_hz,
                        crossover_hz * 1.15,
                        0.707,
                        damping_db * 0.5,
                    )
                } else {
                    recombined
                }
            }
            MsDeesserMode::DynamicShelf => {
                let total_shelf_db = clamp_f64(applied_gr + damping_db * 0.35, -24.0, 0.0);
                self.shelf.process(
                    input,
                    sample_rate_hz,
                    crossover_hz,
                    clamp_f64(0.6 + (band.q as f64) * 0.12, 0.5, 1.4),
                    total_shelf_db,
                )
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct StereoMsDeesser {
    params: MsDeesserParams,
    mid: ChannelState,
    side: ChannelState,
    mix_smooth: OnePoleSmooth,
    trim_smooth: OnePoleSmooth,
    bypass_smooth: OnePoleSmooth,
    smooth_coeff: f64,
    corr_ll: f64,
    corr_rr: f64,
    corr_lr: f64,
    corr_coeff: f64,
    processed_frames: u64,
}

impl StereoMsDeesser {
    pub fn new(params: MsDeesserParams) -> Result<Self, MsDeesserError> {
        params.validate()?;
        let sr = params.sample_rate_hz as f64;
        let mut instance = Self {
            params,
            mid: ChannelState::new(),
            side: ChannelState::new(),
            mix_smooth: OnePoleSmooth::new(params.mix as f64),
            trim_smooth: OnePoleSmooth::new(db_to_linear(params.output_trim_db as f64)),
            bypass_smooth: OnePoleSmooth::new(if params.bypass { 1.0 } else { 0.0 }),
            smooth_coeff: exp_f64(-1.0 / (0.008 * sr)),
            corr_ll: 0.0,
            corr_rr: 0.0,
            corr_lr: 0.0,
            corr_coeff: exp_f64(-1.0 / (0.08 * sr)),
            processed_frames: 0,
        };
        instance.sync_coeffs();
        Ok(instance)
    }

    pub fn update_params(&mut self, params: MsDeesserParams) -> Result<(), MsDeesserError> {
        params.validate()?;
        let sr = params.sample_rate_hz as f64;
        self.params = params;
        self.smooth_coeff = exp_f64(-1.0 / (0.008 * sr));
        self.corr_coeff = exp_f64(-1.0 / (0.08 * sr));
        self.sync_coeffs();
        Ok(())
    }

    fn sync_coeffs(&mut self) {
        let sr = self.params.sample_rate_hz as f64;
        let xover = self.params.damping_crossover_hz as f64;
        self.mid.update_coeffs(sr, &self.params.mid_band, xover);
        self.side.update_coeffs(sr, &self.params.side_band, xover);
    }

    pub fn reset(&mut self) {
        self.mid.reset();
        self.side.reset();
        self.mix_smooth.reset(self.params.mix as f64);
        self.trim_smooth
            .reset(db_to_linear(self.params.output_trim_db as f64));
        self.bypass_smooth
            .reset(if self.params.bypass { 1.0 } else { 0.0 });
        self.corr_ll = 0.0;
        self.corr_rr = 0.0;
        self.corr_lr = 0.0;
        self.processed_frames = 0;
    }

    pub fn params(&self) -> &MsDeesserParams {
        &self.params
    }

    pub fn telemetry(&self) -> MsDeesserTelemetry {
        let denom = sqrt_f64(max_f64(self.corr_ll * self.corr_rr, EPS_LINEAR));
        let correlation = clamp_f64(self.corr_lr / denom, -1.0, 1.0) as f32;
        MsDeesserTelemetry {
            mid_gr_db: self.mid.gr_db_smooth as f32,
            side_gr_db: self.side.gr_db_smooth as f32,
            mid_peak_gr_db: self.mid.peak_gr_db as f32,
            side_peak_gr_db: self.side.peak_gr_db as f32,
            mid_damping_db: self.mid.last_damping_db as f32,
            side_damping_db: self.side.last_damping_db as f32,
            mid_detector_db: self.mid.last_detector_db as f32,
            side_detector_db: self.side.last_detector_db as f32,
            correlation,
            processed_frames: self.processed_frames,
        }
    }

    #[inline]
    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        let (mid_in, side_in) = encode_ms(dry_l, dry_r);

        let mid_level_db = self.mid.detect_level_db(mid_in, &self.params.mid_band);
        let side_level_db = self.side.detect_level_db(side_in, &self.params.side_band);

        let raw_mid_gr = if self.params.mid_band.enabled {
            compute_gain_reduction_db(
                mid_level_db,
                self.params.mid_band.threshold_db as f64,
                self.params.mid_band.ratio as f64,
                self.params.mid_band.knee_db as f64,
                self.params.mid_band.max_reduction_db as f64,
            )
        } else {
            0.0
        };
        let raw_side_gr = if self.params.side_band.enabled {
            compute_gain_reduction_db(
                side_level_db,
                self.params.side_band.threshold_db as f64,
                self.params.side_band.ratio as f64,
                self.params.side_band.knee_db as f64,
                self.params.side_band.max_reduction_db as f64,
            )
        } else {
            0.0
        };

        let (mid_gr, side_gr) = match self.params.target {
            DetectionTarget::MidOnly => (raw_mid_gr, 0.0),
            DetectionTarget::SideOnly => (0.0, raw_side_gr),
            DetectionTarget::IndependentMs => {
                let link = self.params.stereo_link as f64;
                let shared = min_f64(raw_mid_gr, raw_side_gr);
                (
                    raw_mid_gr * (1.0 - link) + shared * link,
                    raw_side_gr * (1.0 - link) + shared * link,
                )
            }
            DetectionTarget::LinkedMs => {
                let shared = min_f64(raw_mid_gr, raw_side_gr);
                (shared, shared)
            }
        };

        let sr = self.params.sample_rate_hz as f64;
        let xover = self.params.damping_crossover_hz as f64;

        let mid_proc = if matches!(self.params.target, DetectionTarget::SideOnly) {
            self.mid.gr_db_smooth = 0.0;
            self.mid.last_damping_db = 0.0;
            mid_in
        } else {
            self.mid.apply_reduction(
                mid_in,
                mid_gr,
                self.params.mode,
                &self.params.mid_band,
                sr,
                xover,
            )
        };
        let side_proc = if matches!(self.params.target, DetectionTarget::MidOnly) {
            self.side.gr_db_smooth = 0.0;
            self.side.last_damping_db = 0.0;
            side_in
        } else {
            self.side.apply_reduction(
                side_in,
                side_gr,
                self.params.mode,
                &self.params.side_band,
                sr,
                xover,
            )
        };

        let tilt_half_db = (self.params.mid_side_tilt_db as f64) * 0.5;
        let mid_tilted = mid_proc * db_to_linear(-tilt_half_db);
        let side_tilted = side_proc * db_to_linear(tilt_half_db);

        let (wet_l, wet_r) = match self.params.audition {
            AuditionMode::Normal => decode_ms(mid_tilted, side_tilted),
            AuditionMode::MidDelta => {
                let delta = mid_in - mid_proc;
                (delta, delta)
            }
            AuditionMode::SideDelta => {
                let delta = side_in - side_proc;
                (delta, -delta)
            }
            AuditionMode::MidSidechain => {
                let sc = self.mid.last_sidechain;
                (sc, sc)
            }
            AuditionMode::SideSidechain => {
                let sc = self.side.last_sidechain;
                (sc, -sc)
            }
        };

        let mix = self
            .mix_smooth
            .tick(self.params.mix as f64, self.smooth_coeff);
        let trim = self.trim_smooth.tick(
            db_to_linear(self.params.output_trim_db as f64),
            self.smooth_coeff,
        );
        let bypass = self.bypass_smooth.tick(
            if self.params.bypass { 1.0 } else { 0.0 },
            self.smooth_coeff,
        );

        let blended_l = (dry_l * (1.0 - mix) + wet_l * mix) * trim;
        let blended_r = (dry_r * (1.0 - mix) + wet_r * mix) * trim;

        let out_l = blended_l * (1.0 - bypass) + dry_l * bypass;
        let out_r = blended_r * (1.0 - bypass) + dry_r * bypass;

        self.corr_ll = out_l * out_l + self.corr_coeff * (self.corr_ll - out_l * out_l);
        self.corr_rr = out_r * out_r + self.corr_coeff * (self.corr_rr - out_r * out_r);
        self.corr_lr = out_l * out_r + self.corr_coeff * (self.corr_lr - out_l * out_r);
        self.processed_frames = self.processed_frames.saturating_add(1);

        let final_l = clamp_f32(
            if out_l.is_finite() { out_l as f32 } else { 0.0 },
            -16.0,
            16.0,
        );
        let final_r = clamp_f32(
            if out_r.is_finite() { out_r as f32 } else { 0.0 },
            -16.0,
            16.0,
        );
        (final_l, final_r)
    }

    pub fn process_buffer(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), MsDeesserError> {
        if left.len() != right.len() {
            return Err(MsDeesserError::MismatchedBufferLengths);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
