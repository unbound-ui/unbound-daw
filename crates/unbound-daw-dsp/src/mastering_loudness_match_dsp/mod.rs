use core::error::Error;
use core::f64::consts::{LN_2, LN_10, PI, TAU};
use core::fmt;

const BAND_COUNT: usize = 4;
const CROSSOVER_COUNT: usize = 3;
const MAX_BLOCK_FRAMES: usize = 2048;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_TARGET_LUFS: f64 = -70.0;
const MAX_TARGET_LUFS: f64 = -3.0;
const MAX_GAIN_LIMIT_DB: f64 = 24.0;
const MIN_SMOOTHING_MS: f64 = 1.0;
const MAX_SMOOTHING_MS: f64 = 2000.0;
const MIN_CEILING_DBTP: f64 = -12.0;
const MAX_CEILING_DBTP: f64 = 0.0;
const MIN_GATE_DBFS: f64 = -90.0;
const MAX_GATE_DBFS: f64 = -10.0;
const EPSILON_POWER: f64 = 1.0e-18;
const EPSILON_LINEAR: f64 = 1.0e-9;
const LUFS_OFFSET_DB: f64 = -0.691;
const SQRT_HALF: f64 = core::f64::consts::FRAC_1_SQRT_2;
const SQRT_TWO: f64 = core::f64::consts::SQRT_2;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const INV_TWO_PI: f64 = 1.0 / TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoudnessMatchError {
    InvalidSampleRate,
    InvalidCrossoverFrequencies,
    InvalidTargetLoudness,
    InvalidMaxGainDb,
    InvalidSmoothingMs,
    InvalidCeilingDb,
    InvalidGateThreshold,
    InvalidMatchStrength,
    InvalidBandWeights,
    EmptyBuffer,
    ChannelLengthMismatch,
    BlockTooLarge,
    NonFiniteInput,
    SignalBelowGate,
}

impl fmt::Display for LoudnessMatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCrossoverFrequencies => "分频点设置无效，必须严格递增且低于奈奎斯特频率",
            Self::InvalidTargetLoudness => "目标响度无效，必须在 -70 LUFS 至 -3 LUFS 之间",
            Self::InvalidMaxGainDb => "最大增益调整范围无效，必须在 0 dB 至 24 dB 之间",
            Self::InvalidSmoothingMs => "平滑时间常数无效，必须在 1 ms 至 2000 ms 之间",
            Self::InvalidCeilingDb => "真峰值上限无效，必须在 -12 dBTP 至 0 dBTP 之间",
            Self::InvalidGateThreshold => "门限阈值无效，必须在 -90 dBFS 至 -10 dBFS 之间",
            Self::InvalidMatchStrength => "匹配强度无效，必须在 0.0 至 1.0 之间",
            Self::InvalidBandWeights => "频段权重无效，必须为非负有限数值且不能全为零",
            Self::EmptyBuffer => "音频缓冲区不能为空",
            Self::ChannelLengthMismatch => "左右声道缓冲区长度不一致",
            Self::BlockTooLarge => "音频块长度超过实时处理上限 2048 采样帧",
            Self::NonFiniteInput => "检测到非有限音频采样值",
            Self::SignalBelowGate => "输入信号能量低于有效分析门限，无法完成响度匹配",
        };
        f.write_str(message)
    }
}

impl Error for LoudnessMatchError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessMatchConfig {
    pub sample_rate_hz: f64,
    pub crossovers_hz: [f64; CROSSOVER_COUNT],
    pub target_lufs: f64,
    pub max_band_gain_db: f64,
    pub max_global_gain_db: f64,
    pub ceiling_dbtp: f64,
    pub smoothing_ms: f64,
    pub gate_threshold_dbfs: f64,
    pub band_weights: [f64; BAND_COUNT],
    pub match_strength: f64,
}

impl Default for LoudnessMatchConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            crossovers_hz: [120.0, 1000.0, 6000.0],
            target_lufs: -14.0,
            max_band_gain_db: 9.0,
            max_global_gain_db: 12.0,
            ceiling_dbtp: -1.0,
            smoothing_ms: 120.0,
            gate_threshold_dbfs: -60.0,
            band_weights: [1.0, 1.0, 1.0, 1.0],
            match_strength: 1.0,
        }
    }
}

impl LoudnessMatchConfig {
    pub fn validate(&self) -> Result<(), LoudnessMatchError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(LoudnessMatchError::InvalidSampleRate);
        }

        let nyquist = self.sample_rate_hz * 0.5;
        let mut prev = 15.0;
        let mut idx = 0usize;
        while idx < CROSSOVER_COUNT {
            let freq = self.crossovers_hz[idx];
            if !freq.is_finite() || freq <= prev || freq >= nyquist * 0.92 {
                return Err(LoudnessMatchError::InvalidCrossoverFrequencies);
            }
            prev = freq;
            idx += 1;
        }

        if !self.target_lufs.is_finite()
            || self.target_lufs < MIN_TARGET_LUFS
            || self.target_lufs > MAX_TARGET_LUFS
        {
            return Err(LoudnessMatchError::InvalidTargetLoudness);
        }

        if !self.max_band_gain_db.is_finite()
            || self.max_band_gain_db < 0.0
            || self.max_band_gain_db > MAX_GAIN_LIMIT_DB
            || !self.max_global_gain_db.is_finite()
            || self.max_global_gain_db < 0.0
            || self.max_global_gain_db > MAX_GAIN_LIMIT_DB
        {
            return Err(LoudnessMatchError::InvalidMaxGainDb);
        }

        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(LoudnessMatchError::InvalidSmoothingMs);
        }

        if !self.ceiling_dbtp.is_finite()
            || self.ceiling_dbtp < MIN_CEILING_DBTP
            || self.ceiling_dbtp > MAX_CEILING_DBTP
        {
            return Err(LoudnessMatchError::InvalidCeilingDb);
        }

        if !self.gate_threshold_dbfs.is_finite()
            || self.gate_threshold_dbfs < MIN_GATE_DBFS
            || self.gate_threshold_dbfs > MAX_GATE_DBFS
        {
            return Err(LoudnessMatchError::InvalidGateThreshold);
        }

        if !self.match_strength.is_finite()
            || self.match_strength < 0.0
            || self.match_strength > 1.0
        {
            return Err(LoudnessMatchError::InvalidMatchStrength);
        }

        let mut weight_sum = 0.0;
        let mut b = 0usize;
        while b < BAND_COUNT {
            let w = self.band_weights[b];
            if !w.is_finite() || w < 0.0 {
                return Err(LoudnessMatchError::InvalidBandWeights);
            }
            weight_sum += w;
            b += 1;
        }
        if weight_sum <= EPSILON_LINEAR {
            return Err(LoudnessMatchError::InvalidBandWeights);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessProfile {
    pub integrated_lufs: f64,
    pub band_lufs: [f64; BAND_COUNT],
    pub peak_dbtp: f64,
    pub gated_frames: u64,
    pub total_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandMatchSolution {
    pub global_gain_db: f64,
    pub band_gains_db: [f64; BAND_COUNT],
    pub band_gains_linear: [f64; BAND_COUNT],
    pub estimated_output_lufs: f64,
    pub estimated_peak_dbtp: f64,
    pub limiter_engaged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatchTelemetry {
    pub input_lufs: f64,
    pub output_lufs: f64,
    pub peak_in_dbtp: f64,
    pub peak_out_dbtp: f64,
    pub applied_band_gains_db: [f64; BAND_COUNT],
    pub limiter_gain_reduction_db: f64,
    pub frames_processed: u64,
}

impl Default for MatchTelemetry {
    fn default() -> Self {
        Self {
            input_lufs: -120.0,
            output_lufs: -120.0,
            peak_in_dbtp: -120.0,
            peak_out_dbtp: -120.0,
            applied_band_gains_db: [0.0; BAND_COUNT],
            limiter_gain_reduction_db: 0.0,
            frames_processed: 0,
        }
    }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn clamp_f64(x: f64, low: f64, high: f64) -> f64 {
    if x < low {
        low
    } else if x > high {
        high
    } else {
        x
    }
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    let truncated = x as i64;
    let t_f64 = truncated as f64;
    if t_f64 > x { t_f64 - 1.0 } else { t_f64 }
}

#[inline]
fn exp_f64(x: f64) -> f64 {
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -745.0 {
        return 0.0;
    }
    let k_f64 = floor_f64(x / LN_2 + 0.5);
    let k = k_f64 as i64;
    let r = x - k_f64 * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1usize;
    while n <= 14 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }

    let biased = k + 1023;
    if biased <= 0 {
        return 0.0;
    }
    if biased >= 2047 {
        return f64::INFINITY;
    }
    let scale = f64::from_bits((biased as u64) << 52);
    sum * scale
}

#[inline]
fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if !x.is_finite() {
        return x;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64;
    let mant_bits = bits & 0x000f_ffff_ffff_ffff;
    let mut m = f64::from_bits(mant_bits | 0x3ff0_0000_0000_0000);
    let mut k = exp_raw - 1023;
    if m > SQRT_TWO {
        m *= 0.5;
        k += 1;
    } else if m < SQRT_HALF {
        m *= 2.0;
        k -= 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut pow_u = u;
    let mut sum = u;
    let mut d = 3usize;
    while d <= 19 {
        pow_u *= u2;
        sum += pow_u / (d as f64);
        d += 2;
    }
    2.0 * sum + (k as f64) * LN_2
}

#[inline]
fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

#[inline]
fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

#[inline]
fn sin_cos_f64(x: f64) -> (f64, f64) {
    let wraps = floor_f64(x * INV_TWO_PI + 0.5);
    let mut t = x - wraps * TAU;
    let mut sign_cos = 1.0;
    if t > HALF_PI {
        t = PI - t;
        sign_cos = -1.0;
    } else if t < -HALF_PI {
        t = -PI - t;
        sign_cos = -1.0;
    }
    let t2 = t * t;
    let mut s_term = t;
    let mut s_sum = t;
    let mut c_term = 1.0;
    let mut c_sum = 1.0;
    let mut k = 1usize;
    while k <= 8 {
        let two_k = (2 * k) as f64;
        let two_k_minus_1 = (2 * k - 1) as f64;
        let two_k_plus_1 = (2 * k + 1) as f64;
        c_term *= -t2 / (two_k_minus_1 * two_k);
        c_sum += c_term;
        s_term *= -t2 / (two_k * two_k_plus_1);
        s_sum += s_term;
        k += 1;
    }
    (s_sum, sign_cos * c_sum)
}

#[inline]
fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    if abs_f64(c) < EPSILON_LINEAR {
        if s >= 0.0 { 1.0e9 } else { -1.0e9 }
    } else {
        s / c
    }
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db * 0.05)
}

#[inline]
fn linear_to_db(lin: f64) -> f64 {
    20.0 * log10_f64(if lin < EPSILON_LINEAR {
        EPSILON_LINEAR
    } else {
        lin
    })
}

#[inline]
fn power_to_lufs(power: f64) -> f64 {
    let clamped = if power < EPSILON_POWER {
        EPSILON_POWER
    } else {
        power
    };
    LUFS_OFFSET_DB + 10.0 * log10_f64(clamped)
}

#[inline]
fn lufs_to_power(lufs: f64) -> f64 {
    pow10_f64((lufs - LUFS_OFFSET_DB) * 0.1)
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
    fn butterworth_lp(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w * SQRT_HALF;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b1 = (1.0 - cos_w) * inv_a0;
        Self {
            b0: b1 * 0.5,
            b1,
            b2: b1 * 0.5,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn butterworth_hp(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w * SQRT_HALF;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b1 = -(1.0 + cos_w) * inv_a0;
        Self {
            b0: -b1 * 0.5,
            b1,
            b2: -b1 * 0.5,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn allpass_2nd(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w * SQRT_HALF;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 - alpha) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: 1.0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn k_weighting_pre_shelf(sample_rate_hz: f64) -> Self {
        let f0 = 1681.974450955533;
        let g_db = 3.999843853973347;
        let q = 0.7071752369554196;
        let k = tan_f64(PI * f0 / sample_rate_hz);
        let vh = pow10_f64(g_db / 20.0);
        let vb = pow10_f64(g_db / 40.0);
        let k2 = k * k;
        let a0 = 1.0 + k / q + k2;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (vh + vb * k / q + k2) * inv_a0,
            b1: (2.0 * (k2 - vh)) * inv_a0,
            b2: (vh - vb * k / q + k2) * inv_a0,
            a1: (2.0 * (k2 - 1.0)) * inv_a0,
            a2: (1.0 - k / q + k2) * inv_a0,
        }
    }

    fn k_weighting_rlb_hp(sample_rate_hz: f64) -> Self {
        let f0 = 38.13547087602444;
        let q = 0.5003270373238773;
        let k = tan_f64(PI * f0 / sample_rate_hz);
        let k2 = k * k;
        let a0 = 1.0 + k / q + k2;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: inv_a0,
            b1: -2.0 * inv_a0,
            b2: inv_a0,
            a1: (2.0 * (k2 - 1.0)) * inv_a0,
            a2: (1.0 - k / q + k2) * inv_a0,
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

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.coeffs.b0 * x + self.z1;
        self.z1 = self.coeffs.b1 * x - self.coeffs.a1 * y + self.z2;
        self.z2 = self.coeffs.b2 * x - self.coeffs.a2 * y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct KWeightingFilter {
    shelf: BiquadState,
    hp: BiquadState,
}

impl KWeightingFilter {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            shelf: BiquadState::new(BiquadCoeffs::k_weighting_pre_shelf(sample_rate_hz)),
            hp: BiquadState::new(BiquadCoeffs::k_weighting_rlb_hp(sample_rate_hz)),
        }
    }

    fn reset(&mut self) {
        self.shelf.reset();
        self.hp.reset();
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        self.hp.process(self.shelf.process(x))
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4Pair {
    lp1: BiquadState,
    lp2: BiquadState,
    hp1: BiquadState,
    hp2: BiquadState,
}

impl Lr4Pair {
    fn new(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let lp = BiquadCoeffs::butterworth_lp(freq_hz, sample_rate_hz);
        let hp = BiquadCoeffs::butterworth_hp(freq_hz, sample_rate_hz);
        Self {
            lp1: BiquadState::new(lp),
            lp2: BiquadState::new(lp),
            hp1: BiquadState::new(hp),
            hp2: BiquadState::new(hp),
        }
    }

    fn update(&mut self, freq_hz: f64, sample_rate_hz: f64) {
        let lp = BiquadCoeffs::butterworth_lp(freq_hz, sample_rate_hz);
        let hp = BiquadCoeffs::butterworth_hp(freq_hz, sample_rate_hz);
        self.lp1.set_coeffs(lp);
        self.lp2.set_coeffs(lp);
        self.hp1.set_coeffs(hp);
        self.hp2.set_coeffs(hp);
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    #[inline]
    fn split(&mut self, x: f64) -> (f64, f64) {
        let low = self.lp2.process(self.lp1.process(x));
        let high = self.hp2.process(self.hp1.process(x));
        (low, high)
    }
}

#[derive(Debug, Clone, Copy)]
struct FourBandSplitter {
    low_mid: Lr4Pair,
    mid_high: Lr4Pair,
    high_air: Lr4Pair,
    ap_low_at_mid: BiquadState,
    ap_low_at_high: BiquadState,
    ap_mid_at_high: BiquadState,
}

impl FourBandSplitter {
    fn new(crossovers_hz: [f64; CROSSOVER_COUNT], sample_rate_hz: f64) -> Self {
        Self {
            low_mid: Lr4Pair::new(crossovers_hz[0], sample_rate_hz),
            mid_high: Lr4Pair::new(crossovers_hz[1], sample_rate_hz),
            high_air: Lr4Pair::new(crossovers_hz[2], sample_rate_hz),
            ap_low_at_mid: BiquadState::new(BiquadCoeffs::allpass_2nd(
                crossovers_hz[1],
                sample_rate_hz,
            )),
            ap_low_at_high: BiquadState::new(BiquadCoeffs::allpass_2nd(
                crossovers_hz[2],
                sample_rate_hz,
            )),
            ap_mid_at_high: BiquadState::new(BiquadCoeffs::allpass_2nd(
                crossovers_hz[2],
                sample_rate_hz,
            )),
        }
    }

    fn update(&mut self, crossovers_hz: [f64; CROSSOVER_COUNT], sample_rate_hz: f64) {
        self.low_mid.update(crossovers_hz[0], sample_rate_hz);
        self.mid_high.update(crossovers_hz[1], sample_rate_hz);
        self.high_air.update(crossovers_hz[2], sample_rate_hz);
        self.ap_low_at_mid
            .set_coeffs(BiquadCoeffs::allpass_2nd(crossovers_hz[1], sample_rate_hz));
        self.ap_low_at_high
            .set_coeffs(BiquadCoeffs::allpass_2nd(crossovers_hz[2], sample_rate_hz));
        self.ap_mid_at_high
            .set_coeffs(BiquadCoeffs::allpass_2nd(crossovers_hz[2], sample_rate_hz));
    }

    fn reset(&mut self) {
        self.low_mid.reset();
        self.mid_high.reset();
        self.high_air.reset();
        self.ap_low_at_mid.reset();
        self.ap_low_at_high.reset();
        self.ap_mid_at_high.reset();
    }

    #[inline]
    fn split(&mut self, x: f64) -> [f64; BAND_COUNT] {
        let (low_raw, rest_mid) = self.low_mid.split(x);
        let (low_mid_raw, rest_high) = self.mid_high.split(rest_mid);
        let (high_mid, air) = self.high_air.split(rest_high);

        let low = self
            .ap_low_at_high
            .process(self.ap_low_at_mid.process(low_raw));
        let low_mid = self.ap_mid_at_high.process(low_mid_raw);
        [low, low_mid, high_mid, air]
    }
}

#[derive(Debug, Clone, Copy)]
struct TruePeakDetector {
    history: [f64; 4],
}

impl TruePeakDetector {
    fn new() -> Self {
        Self { history: [0.0; 4] }
    }

    fn reset(&mut self) {
        self.history = [0.0; 4];
    }

    #[inline]
    fn push_and_peak(&mut self, sample: f64) -> f64 {
        self.history[0] = self.history[1];
        self.history[1] = self.history[2];
        self.history[2] = self.history[3];
        self.history[3] = sample;

        let y0 = self.history[0];
        let y1 = self.history[1];
        let y2 = self.history[2];
        let y3 = self.history[3];

        let mut peak = abs_f64(y1);
        let p2 = abs_f64(y2);
        if p2 > peak {
            peak = p2;
        }

        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);

        let mut step = 1usize;
        while step < 4 {
            let t = (step as f64) * 0.25;
            let interp = ((c3 * t + c2) * t + c1) * t + c0;
            let mag = abs_f64(interp);
            if mag > peak {
                peak = mag;
            }
            step += 1;
        }
        peak
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, smoothing_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: Self::compute_coeff(smoothing_ms, sample_rate_hz),
        }
    }

    fn compute_coeff(smoothing_ms: f64, sample_rate_hz: f64) -> f64 {
        let tau_samples = (smoothing_ms * 0.001 * sample_rate_hz).max(1.0);
        exp_f64(-1.0 / tau_samples)
    }

    fn set_time(&mut self, smoothing_ms: f64, sample_rate_hz: f64) {
        self.coeff = Self::compute_coeff(smoothing_ms, sample_rate_hz);
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next(&mut self) -> f64 {
        self.current = self.target + self.coeff * (self.current - self.target);
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LoudnessAnalyzer {
    config: LoudnessMatchConfig,
    k_left: KWeightingFilter,
    k_right: KWeightingFilter,
    splitter_left: FourBandSplitter,
    splitter_right: FourBandSplitter,
    peak_left: TruePeakDetector,
    peak_right: TruePeakDetector,
    gate_power: f64,
    total_energy: f64,
    band_energy: [f64; BAND_COUNT],
    peak_linear: f64,
    gated_frames: u64,
    total_frames: u64,
}

impl LoudnessAnalyzer {
    pub fn new(config: LoudnessMatchConfig) -> Result<Self, LoudnessMatchError> {
        config.validate()?;
        Ok(Self {
            k_left: KWeightingFilter::new(config.sample_rate_hz),
            k_right: KWeightingFilter::new(config.sample_rate_hz),
            splitter_left: FourBandSplitter::new(config.crossovers_hz, config.sample_rate_hz),
            splitter_right: FourBandSplitter::new(config.crossovers_hz, config.sample_rate_hz),
            peak_left: TruePeakDetector::new(),
            peak_right: TruePeakDetector::new(),
            gate_power: pow10_f64(config.gate_threshold_dbfs * 0.1),
            total_energy: 0.0,
            band_energy: [0.0; BAND_COUNT],
            peak_linear: 0.0,
            gated_frames: 0,
            total_frames: 0,
            config,
        })
    }

    pub fn reset(&mut self) {
        self.k_left.reset();
        self.k_right.reset();
        self.splitter_left.reset();
        self.splitter_right.reset();
        self.peak_left.reset();
        self.peak_right.reset();
        self.total_energy = 0.0;
        self.band_energy = [0.0; BAND_COUNT];
        self.peak_linear = 0.0;
        self.gated_frames = 0;
        self.total_frames = 0;
    }

    pub fn config(&self) -> &LoudnessMatchConfig {
        &self.config
    }

    pub fn process_stereo(
        &mut self,
        left: &[f64],
        right: &[f64],
    ) -> Result<(), LoudnessMatchError> {
        if left.is_empty() {
            return Err(LoudnessMatchError::EmptyBuffer);
        }
        if left.len() != right.len() {
            return Err(LoudnessMatchError::ChannelLengthMismatch);
        }

        let mut i = 0usize;
        while i < left.len() {
            let l = left[i];
            let r = right[i];
            if !l.is_finite() || !r.is_finite() {
                return Err(LoudnessMatchError::NonFiniteInput);
            }

            let pl = self.peak_left.push_and_peak(l);
            let pr = self.peak_right.push_and_peak(r);
            if pl > self.peak_linear {
                self.peak_linear = pl;
            }
            if pr > self.peak_linear {
                self.peak_linear = pr;
            }

            let kl = self.k_left.process(l);
            let kr = self.k_right.process(r);
            let frame_power = 0.5 * (kl * kl + kr * kr);

            let bl = self.splitter_left.split(kl);
            let br = self.splitter_right.split(kr);

            self.total_frames += 1;
            if frame_power >= self.gate_power {
                self.total_energy += frame_power;
                let mut b = 0usize;
                while b < BAND_COUNT {
                    self.band_energy[b] += 0.5 * (bl[b] * bl[b] + br[b] * br[b]);
                    b += 1;
                }
                self.gated_frames += 1;
            }
            i += 1;
        }
        Ok(())
    }

    pub fn finalize(&self) -> Result<LoudnessProfile, LoudnessMatchError> {
        if self.gated_frames == 0 {
            return Err(LoudnessMatchError::SignalBelowGate);
        }
        let inv_n = 1.0 / (self.gated_frames as f64);
        let integrated_lufs = power_to_lufs(self.total_energy * inv_n);
        let mut band_lufs = [0.0; BAND_COUNT];
        let mut b = 0usize;
        while b < BAND_COUNT {
            band_lufs[b] = power_to_lufs(self.band_energy[b] * inv_n);
            b += 1;
        }
        Ok(LoudnessProfile {
            integrated_lufs,
            band_lufs,
            peak_dbtp: linear_to_db(self.peak_linear),
            gated_frames: self.gated_frames,
            total_frames: self.total_frames,
        })
    }
}

pub fn compute_match_solution(
    source: &LoudnessProfile,
    reference: &LoudnessProfile,
    config: &LoudnessMatchConfig,
) -> Result<BandMatchSolution, LoudnessMatchError> {
    config.validate()?;
    if source.gated_frames == 0 || reference.gated_frames == 0 {
        return Err(LoudnessMatchError::SignalBelowGate);
    }

    let mut weight_sum = 0.0;
    let mut b = 0usize;
    while b < BAND_COUNT {
        weight_sum += config.band_weights[b];
        b += 1;
    }

    let target_offset = config.target_lufs - reference.integrated_lufs;
    let mut raw_band_gains = [0.0; BAND_COUNT];
    let mut band_gains_db = [0.0; BAND_COUNT];
    let mut est_power = 0.0;

    let mut idx = 0usize;
    while idx < BAND_COUNT {
        let ref_band_target = reference.band_lufs[idx] + target_offset;
        let delta = (ref_band_target - source.band_lufs[idx]) * config.match_strength;
        let weight_norm = config.band_weights[idx] / weight_sum * (BAND_COUNT as f64);
        let weighted_delta = delta * clamp_f64(weight_norm, 0.0, 2.0);
        raw_band_gains[idx] = clamp_f64(
            weighted_delta,
            -config.max_band_gain_db,
            config.max_band_gain_db,
        );
        est_power += lufs_to_power(source.band_lufs[idx] + raw_band_gains[idx]);
        idx += 1;
    }

    let estimated_pre_trim_lufs = power_to_lufs(est_power);
    let global_gain_db = clamp_f64(
        config.target_lufs - estimated_pre_trim_lufs,
        -config.max_global_gain_db,
        config.max_global_gain_db,
    );

    let mut max_band_boost = 0.0;
    let mut band_gains_linear = [1.0; BAND_COUNT];
    let mut k = 0usize;
    while k < BAND_COUNT {
        let total_db = clamp_f64(
            raw_band_gains[k] + global_gain_db,
            -MAX_GAIN_LIMIT_DB,
            MAX_GAIN_LIMIT_DB,
        );
        band_gains_db[k] = total_db;
        band_gains_linear[k] = db_to_linear(total_db);
        if total_db > max_band_boost {
            max_band_boost = total_db;
        }
        k += 1;
    }

    let estimated_output_lufs = estimated_pre_trim_lufs + global_gain_db;
    let raw_peak_dbtp = source.peak_dbtp + max_band_boost;
    let limiter_engaged = raw_peak_dbtp > config.ceiling_dbtp;
    let estimated_peak_dbtp = if limiter_engaged {
        config.ceiling_dbtp
    } else {
        raw_peak_dbtp
    };

    Ok(BandMatchSolution {
        global_gain_db,
        band_gains_db,
        band_gains_linear,
        estimated_output_lufs,
        estimated_peak_dbtp,
        limiter_engaged,
    })
}

pub fn compute_target_lufs_solution(
    source: &LoudnessProfile,
    config: &LoudnessMatchConfig,
) -> Result<BandMatchSolution, LoudnessMatchError> {
    config.validate()?;
    if source.gated_frames == 0 {
        return Err(LoudnessMatchError::SignalBelowGate);
    }

    let global_gain_db = clamp_f64(
        (config.target_lufs - source.integrated_lufs) * config.match_strength,
        -config.max_global_gain_db,
        config.max_global_gain_db,
    );
    let gain_linear = db_to_linear(global_gain_db);
    let estimated_output_lufs = source.integrated_lufs + global_gain_db;
    let raw_peak_dbtp = source.peak_dbtp + global_gain_db;
    let limiter_engaged = raw_peak_dbtp > config.ceiling_dbtp;
    let estimated_peak_dbtp = if limiter_engaged {
        config.ceiling_dbtp
    } else {
        raw_peak_dbtp
    };

    Ok(BandMatchSolution {
        global_gain_db,
        band_gains_db: [global_gain_db; BAND_COUNT],
        band_gains_linear: [gain_linear; BAND_COUNT],
        estimated_output_lufs,
        estimated_peak_dbtp,
        limiter_engaged,
    })
}

#[derive(Debug, Clone, Copy)]
pub struct MasteringLoudnessMatcher {
    config: LoudnessMatchConfig,
    splitter_left: FourBandSplitter,
    splitter_right: FourBandSplitter,
    k_in_left: KWeightingFilter,
    k_in_right: KWeightingFilter,
    k_out_left: KWeightingFilter,
    k_out_right: KWeightingFilter,
    peak_in_left: TruePeakDetector,
    peak_in_right: TruePeakDetector,
    peak_out_left: TruePeakDetector,
    peak_out_right: TruePeakDetector,
    band_smoothers: [OnePoleSmoother; BAND_COUNT],
    ceiling_linear: f64,
    limiter_env: f64,
    limiter_release_coeff: f64,
    telemetry: MatchTelemetry,
}

impl MasteringLoudnessMatcher {
    pub fn new(config: LoudnessMatchConfig) -> Result<Self, LoudnessMatchError> {
        config.validate()?;
        let smoother = OnePoleSmoother::new(1.0, config.smoothing_ms, config.sample_rate_hz);
        Ok(Self {
            splitter_left: FourBandSplitter::new(config.crossovers_hz, config.sample_rate_hz),
            splitter_right: FourBandSplitter::new(config.crossovers_hz, config.sample_rate_hz),
            k_in_left: KWeightingFilter::new(config.sample_rate_hz),
            k_in_right: KWeightingFilter::new(config.sample_rate_hz),
            k_out_left: KWeightingFilter::new(config.sample_rate_hz),
            k_out_right: KWeightingFilter::new(config.sample_rate_hz),
            peak_in_left: TruePeakDetector::new(),
            peak_in_right: TruePeakDetector::new(),
            peak_out_left: TruePeakDetector::new(),
            peak_out_right: TruePeakDetector::new(),
            band_smoothers: [smoother; BAND_COUNT],
            ceiling_linear: db_to_linear(config.ceiling_dbtp),
            limiter_env: 1.0,
            limiter_release_coeff: exp_f64(-1.0 / (0.08 * config.sample_rate_hz).max(1.0)),
            telemetry: MatchTelemetry::default(),
            config,
        })
    }

    pub fn reset(&mut self) {
        self.splitter_left.reset();
        self.splitter_right.reset();
        self.k_in_left.reset();
        self.k_in_right.reset();
        self.k_out_left.reset();
        self.k_out_right.reset();
        self.peak_in_left.reset();
        self.peak_in_right.reset();
        self.peak_out_left.reset();
        self.peak_out_right.reset();
        let mut b = 0usize;
        while b < BAND_COUNT {
            self.band_smoothers[b].snap(self.band_smoothers[b].target);
            b += 1;
        }
        self.limiter_env = 1.0;
        self.telemetry = MatchTelemetry::default();
    }

    pub fn apply_config(&mut self, config: LoudnessMatchConfig) -> Result<(), LoudnessMatchError> {
        config.validate()?;
        self.splitter_left
            .update(config.crossovers_hz, config.sample_rate_hz);
        self.splitter_right
            .update(config.crossovers_hz, config.sample_rate_hz);
        if abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-3 {
            self.k_in_left = KWeightingFilter::new(config.sample_rate_hz);
            self.k_in_right = KWeightingFilter::new(config.sample_rate_hz);
            self.k_out_left = KWeightingFilter::new(config.sample_rate_hz);
            self.k_out_right = KWeightingFilter::new(config.sample_rate_hz);
        }
        let mut b = 0usize;
        while b < BAND_COUNT {
            self.band_smoothers[b].set_time(config.smoothing_ms, config.sample_rate_hz);
            b += 1;
        }
        self.ceiling_linear = db_to_linear(config.ceiling_dbtp);
        self.limiter_release_coeff = exp_f64(-1.0 / (0.08 * config.sample_rate_hz).max(1.0));
        self.config = config;
        Ok(())
    }

    pub fn set_solution(&mut self, solution: &BandMatchSolution) {
        let mut b = 0usize;
        while b < BAND_COUNT {
            let lin = clamp_f64(
                solution.band_gains_linear[b],
                db_to_linear(-MAX_GAIN_LIMIT_DB),
                db_to_linear(MAX_GAIN_LIMIT_DB),
            );
            self.band_smoothers[b].set_target(lin);
            b += 1;
        }
    }

    pub fn snap_solution(&mut self, solution: &BandMatchSolution) {
        let mut b = 0usize;
        while b < BAND_COUNT {
            let lin = clamp_f64(
                solution.band_gains_linear[b],
                db_to_linear(-MAX_GAIN_LIMIT_DB),
                db_to_linear(MAX_GAIN_LIMIT_DB),
            );
            self.band_smoothers[b].snap(lin);
            b += 1;
        }
    }

    pub fn telemetry(&self) -> MatchTelemetry {
        self.telemetry
    }

    pub fn config(&self) -> &LoudnessMatchConfig {
        &self.config
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<MatchTelemetry, LoudnessMatchError> {
        if left.is_empty() {
            return Err(LoudnessMatchError::EmptyBuffer);
        }
        if left.len() != right.len() {
            return Err(LoudnessMatchError::ChannelLengthMismatch);
        }
        if left.len() > MAX_BLOCK_FRAMES {
            return Err(LoudnessMatchError::BlockTooLarge);
        }

        let mut energy_in = 0.0;
        let mut energy_out = 0.0;
        let mut max_peak_in = 0.0;
        let mut max_peak_out = 0.0;
        let mut min_limiter_gain = 1.0;

        let mut i = 0usize;
        while i < left.len() {
            let in_l = left[i];
            let in_r = right[i];
            if !in_l.is_finite() || !in_r.is_finite() {
                return Err(LoudnessMatchError::NonFiniteInput);
            }

            let pin_l = self.peak_in_left.push_and_peak(in_l);
            let pin_r = self.peak_in_right.push_and_peak(in_r);
            let pin = if pin_l > pin_r { pin_l } else { pin_r };
            if pin > max_peak_in {
                max_peak_in = pin;
            }

            let kin_l = self.k_in_left.process(in_l);
            let kin_r = self.k_in_right.process(in_r);
            energy_in += 0.5 * (kin_l * kin_l + kin_r * kin_r);

            let bands_l = self.splitter_left.split(in_l);
            let bands_r = self.splitter_right.split(in_r);

            let mut sum_l = 0.0;
            let mut sum_r = 0.0;
            let mut b = 0usize;
            while b < BAND_COUNT {
                let g = self.band_smoothers[b].next();
                sum_l += bands_l[b] * g;
                sum_r += bands_r[b] * g;
                b += 1;
            }

            let sample_mag = {
                let al = abs_f64(sum_l);
                let ar = abs_f64(sum_r);
                if al > ar { al } else { ar }
            };
            let desired_gain = if sample_mag > self.ceiling_linear {
                self.ceiling_linear / sample_mag
            } else {
                1.0
            };

            if desired_gain < self.limiter_env {
                self.limiter_env = desired_gain;
            } else {
                self.limiter_env =
                    desired_gain + self.limiter_release_coeff * (self.limiter_env - desired_gain);
            }
            if self.limiter_env < min_limiter_gain {
                min_limiter_gain = self.limiter_env;
            }

            let out_l = clamp_f64(
                sum_l * self.limiter_env,
                -self.ceiling_linear,
                self.ceiling_linear,
            );
            let out_r = clamp_f64(
                sum_r * self.limiter_env,
                -self.ceiling_linear,
                self.ceiling_linear,
            );

            left[i] = out_l;
            right[i] = out_r;

            let pout_l = self.peak_out_left.push_and_peak(out_l);
            let pout_r = self.peak_out_right.push_and_peak(out_r);
            let pout = if pout_l > pout_r { pout_l } else { pout_r };
            if pout > max_peak_out {
                max_peak_out = pout;
            }

            let kout_l = self.k_out_left.process(out_l);
            let kout_r = self.k_out_right.process(out_r);
            energy_out += 0.5 * (kout_l * kout_l + kout_r * kout_r);

            i += 1;
        }

        let inv_n = 1.0 / (left.len() as f64);
        let mut applied_db = [0.0; BAND_COUNT];
        let mut b = 0usize;
        while b < BAND_COUNT {
            applied_db[b] = linear_to_db(self.band_smoothers[b].current);
            b += 1;
        }

        self.telemetry = MatchTelemetry {
            input_lufs: power_to_lufs(energy_in * inv_n),
            output_lufs: power_to_lufs(energy_out * inv_n),
            peak_in_dbtp: linear_to_db(max_peak_in),
            peak_out_dbtp: linear_to_db(max_peak_out),
            applied_band_gains_db: applied_db,
            limiter_gain_reduction_db: linear_to_db(min_limiter_gain),
            frames_processed: self.telemetry.frames_processed + (left.len() as u64),
        };
        Ok(self.telemetry)
    }

    pub fn process_stereo_f32_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<MatchTelemetry, LoudnessMatchError> {
        if left.is_empty() {
            return Err(LoudnessMatchError::EmptyBuffer);
        }
        if left.len() != right.len() {
            return Err(LoudnessMatchError::ChannelLengthMismatch);
        }
        if left.len() > MAX_BLOCK_FRAMES {
            return Err(LoudnessMatchError::BlockTooLarge);
        }

        let mut buf_l = [0.0_f64; MAX_BLOCK_FRAMES];
        let mut buf_r = [0.0_f64; MAX_BLOCK_FRAMES];
        let n = left.len();
        let mut i = 0usize;
        while i < n {
            buf_l[i] = left[i] as f64;
            buf_r[i] = right[i] as f64;
            i += 1;
        }

        let telemetry = self.process_stereo_in_place(&mut buf_l[..n], &mut buf_r[..n])?;
        let mut j = 0usize;
        while j < n {
            left[j] = buf_l[j] as f32;
            right[j] = buf_r[j] as f32;
            j += 1;
        }
        Ok(telemetry)
    }
}

#[cfg(test)]
mod tests;
