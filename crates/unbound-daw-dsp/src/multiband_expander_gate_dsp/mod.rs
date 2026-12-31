use core::error::Error;
use core::fmt;

pub const NUM_BANDS: usize = 4;
pub const NUM_CHANNELS: usize = 2;
pub const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const MIN_CROSSOVER_HZ: f32 = 20.0;
pub const MIN_RATIO: f32 = 1.0;
pub const MAX_RATIO: f32 = 100.0;
pub const MIN_RANGE_DB: f32 = -120.0;
pub const MAX_RANGE_DB: f32 = 0.0;
pub const MIN_THRESHOLD_DB: f32 = -120.0;
pub const MAX_THRESHOLD_DB: f32 = 12.0;
pub const MIN_HYSTERESIS_DB: f32 = 0.0;
pub const MAX_HYSTERESIS_DB: f32 = 30.0;
pub const MIN_TIME_MS: f32 = 0.0;
pub const MAX_TIME_MS: f32 = 10_000.0;
pub const DEFAULT_BYPASS_SMOOTH_MS: f32 = 10.0;
pub const DENORMAL_THRESHOLD: f32 = 1.0e-20;
pub const ENV_FLOOR_LINEAR: f32 = 1.0e-9;
pub const FLOOR_DB: f32 = -180.0;

const PI_F64: f64 = core::f64::consts::PI;
const LN2_F64: f64 = core::f64::consts::LN_2;
const LN10_F64: f64 = core::f64::consts::LN_10;
const INV_LN2_F64: f64 = core::f64::consts::LOG2_E;
const INV_LN10_F64: f64 = core::f64::consts::LOG10_E;
const BUTTERWORTH_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MultibandGateError {
    InvalidSampleRate,
    InvalidCrossoverOrder,
    InvalidCrossoverRange,
    InvalidThreshold,
    InvalidHysteresis,
    InvalidAttackMs,
    InvalidHoldMs,
    InvalidReleaseMs,
    InvalidRangeDb,
    InvalidRatio,
    InvalidStereoLink,
    InvalidBypassSmoothMs,
    InvalidBandIndex,
    InvalidBufferLength,
    InvalidSidechainLength,
}

impl MultibandGateError {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效或超出允许范围（8000 Hz 至 384000 Hz）",
            Self::InvalidCrossoverOrder => "分频点频率无效或未按严格递增顺序排列",
            Self::InvalidCrossoverRange => "分频点频率超出奈奎斯特安全范围",
            Self::InvalidThreshold => "频段阈值无效或超出允许范围（-120 dB 至 12 dB）",
            Self::InvalidHysteresis => "频段滞回值无效或超出允许范围（0 dB 至 30 dB）",
            Self::InvalidAttackMs => "频段启动时间无效或超出允许范围（0 ms 至 10000 ms）",
            Self::InvalidHoldMs => "频段保持时间无效或超出允许范围（0 ms 至 10000 ms）",
            Self::InvalidReleaseMs => "频段释放时间无效或超出允许范围（0 ms 至 10000 ms）",
            Self::InvalidRangeDb => "频段最大衰减范围无效或超出允许范围（-120 dB 至 0 dB）",
            Self::InvalidRatio => "频段扩展比无效或超出允许范围（1.0 至 100.0）",
            Self::InvalidStereoLink => "立体声链接系数无效或超出允许范围（0.0 至 1.0）",
            Self::InvalidBypassSmoothMs => "旁通平滑时间无效或超出允许范围（0 ms 至 10000 ms）",
            Self::InvalidBandIndex => "频段索引超出有效范围（0 至 3）",
            Self::InvalidBufferLength => "输入或输出缓冲区长度不一致或为奇数",
            Self::InvalidSidechainLength => "外部侧链缓冲区长度与主信号不匹配",
        }
    }
}

impl fmt::Display for MultibandGateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Error for MultibandGateError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateMode {
    Gate,
    Expander,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateStage {
    Closed,
    Opening,
    Open,
    Holding,
    Closing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandConfig {
    pub enabled: bool,
    pub mode: GateMode,
    pub threshold_db: f32,
    pub hysteresis_db: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub range_db: f32,
    pub ratio: f32,
    pub stereo_link: f32,
    pub use_external_sidechain: bool,
}

impl Default for BandConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: GateMode::Gate,
            threshold_db: -40.0,
            hysteresis_db: 4.0,
            attack_ms: 1.0,
            hold_ms: 25.0,
            release_ms: 120.0,
            range_db: -80.0,
            ratio: 4.0,
            stereo_link: 1.0,
            use_external_sidechain: false,
        }
    }
}

impl BandConfig {
    pub fn validate(&self) -> Result<(), MultibandGateError> {
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(MultibandGateError::InvalidThreshold);
        }
        if !self.hysteresis_db.is_finite()
            || self.hysteresis_db < MIN_HYSTERESIS_DB
            || self.hysteresis_db > MAX_HYSTERESIS_DB
        {
            return Err(MultibandGateError::InvalidHysteresis);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_TIME_MS
            || self.attack_ms > MAX_TIME_MS
        {
            return Err(MultibandGateError::InvalidAttackMs);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < MIN_TIME_MS || self.hold_ms > MAX_TIME_MS {
            return Err(MultibandGateError::InvalidHoldMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_TIME_MS
            || self.release_ms > MAX_TIME_MS
        {
            return Err(MultibandGateError::InvalidReleaseMs);
        }
        if !self.range_db.is_finite()
            || self.range_db < MIN_RANGE_DB
            || self.range_db > MAX_RANGE_DB
        {
            return Err(MultibandGateError::InvalidRangeDb);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(MultibandGateError::InvalidRatio);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(MultibandGateError::InvalidStereoLink);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MultibandGateConfig {
    pub sample_rate_hz: f32,
    pub crossover_hz: [f32; 3],
    pub bypass: bool,
    pub bypass_smooth_ms: f32,
    pub bands: [BandConfig; NUM_BANDS],
}

impl Default for MultibandGateConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            crossover_hz: [120.0, 1_000.0, 6_000.0],
            bypass: false,
            bypass_smooth_ms: DEFAULT_BYPASS_SMOOTH_MS,
            bands: [BandConfig::default(); NUM_BANDS],
        }
    }
}

impl MultibandGateConfig {
    pub fn validate(&self) -> Result<(), MultibandGateError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(MultibandGateError::InvalidSampleRate);
        }
        validate_crossovers(self.sample_rate_hz, self.crossover_hz)?;
        if !self.bypass_smooth_ms.is_finite()
            || self.bypass_smooth_ms < MIN_TIME_MS
            || self.bypass_smooth_ms > MAX_TIME_MS
        {
            return Err(MultibandGateError::InvalidBypassSmoothMs);
        }
        for band in &self.bands {
            band.validate()?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NumericCounters {
    pub nan_replaced: u64,
    pub inf_replaced: u64,
    pub denormal_flushed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandTelemetry {
    pub stage: [GateStage; NUM_CHANNELS],
    pub gain_reduction_db: [f32; NUM_CHANNELS],
    pub detector_db: [f32; NUM_CHANNELS],
}

impl Default for BandTelemetry {
    fn default() -> Self {
        Self {
            stage: [GateStage::Closed; NUM_CHANNELS],
            gain_reduction_db: [0.0; NUM_CHANNELS],
            detector_db: [FLOOR_DB; NUM_CHANNELS],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProcessorSnapshot {
    pub bands: [BandTelemetry; NUM_BANDS],
    pub bypass_mix: f32,
    pub counters: NumericCounters,
}

fn validate_crossovers(
    sample_rate_hz: f32,
    crossover_hz: [f32; 3],
) -> Result<(), MultibandGateError> {
    let nyquist_guard = sample_rate_hz * 0.49;
    let mut i = 0;
    while i < 3 {
        let f = crossover_hz[i];
        if !f.is_finite() || f < MIN_CROSSOVER_HZ || f > nyquist_guard {
            return Err(MultibandGateError::InvalidCrossoverRange);
        }
        i += 1;
    }
    if !(crossover_hz[0] < crossover_hz[1] && crossover_hz[1] < crossover_hz[2]) {
        return Err(MultibandGateError::InvalidCrossoverOrder);
    }
    Ok(())
}

#[inline]
fn sanitize_f32(x: f32, counters: &mut NumericCounters) -> f32 {
    if x.is_nan() {
        counters.nan_replaced = counters.nan_replaced.saturating_add(1);
        0.0
    } else if !x.is_finite() {
        counters.inf_replaced = counters.inf_replaced.saturating_add(1);
        0.0
    } else if x != 0.0 && x.abs() < DENORMAL_THRESHOLD {
        counters.denormal_flushed = counters.denormal_flushed.saturating_add(1);
        0.0
    } else {
        x
    }
}

#[inline]
fn sanitize_f64_state(x: f64, counters: &mut NumericCounters) -> f64 {
    if x.is_nan() {
        counters.nan_replaced = counters.nan_replaced.saturating_add(1);
        0.0
    } else if !x.is_finite() {
        counters.inf_replaced = counters.inf_replaced.saturating_add(1);
        0.0
    } else if x != 0.0 && x.abs() < 1.0e-30 {
        counters.denormal_flushed = counters.denormal_flushed.saturating_add(1);
        0.0
    } else {
        x
    }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    if (i as f64) > x {
        (i - 1) as f64
    } else {
        i as f64
    }
}

fn round_nearest_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn pure_sin_cos_f64(angle: f64) -> (f64, f64) {
    let two_over_pi = core::f64::consts::FRAC_2_PI;
    let q = round_nearest_i64(angle * two_over_pi);
    let r = angle - (q as f64) * core::f64::consts::FRAC_PI_2;
    let r2 = r * r;
    let s = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0 + r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))));
    let c = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0
                    + r2 * (1.0 / 40_320.0 + r2 * (-1.0 / 3_628_800.0 + r2 / 479_001_600.0)))));
    match q & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn pure_exp_f64(x: f64) -> f64 {
    if x.is_nan() {
        return 0.0;
    }
    if x > 700.0 {
        return f64::from_bits(0x7FE0_0000_0000_0000);
    }
    if x < -700.0 {
        return 0.0;
    }
    let k = floor_f64(x * INV_LN2_F64 + 0.5);
    let ki = k as i64;
    let r = x - k * LN2_F64;
    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_bits = ((ki + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn pure_ln_f64(x: f64) -> f64 {
    if !(x > 0.0) || !x.is_finite() {
        return -100.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7FF) as i64 - 1023;
    let mant_bits = (bits & 0x000F_FFFF_FFFF_FFFF) | (1023_u64 << 52);
    let m = f64::from_bits(mant_bits);
    let (m_norm, e_adj) = if m > core::f64::consts::SQRT_2 {
        (m * 0.5, exp + 1)
    } else {
        (m, exp)
    };
    let t = (m_norm - 1.0) / (m_norm + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = t;
    let mut k = 1;
    while k <= 9 {
        power *= t2;
        sum += power / ((2 * k + 1) as f64);
        k += 1;
    }
    2.0 * sum + (e_adj as f64) * LN2_F64
}

#[inline]
fn linear_to_db(linear: f32) -> f32 {
    let clamped = if linear < ENV_FLOOR_LINEAR {
        ENV_FLOOR_LINEAR
    } else {
        linear
    };
    (20.0 * pure_ln_f64(clamped as f64) * INV_LN10_F64) as f32
}

#[inline]
fn db_to_linear(db: f32) -> f32 {
    pure_exp_f64((db as f64) * LN10_F64 * 0.05) as f32
}

#[inline]
fn time_coeff_ms(time_ms: f32, sample_rate_hz: f32) -> f32 {
    if time_ms <= 0.0 {
        return 1.0;
    }
    let samples = (time_ms as f64) * 0.001 * (sample_rate_hz as f64);
    if samples <= 0.0 {
        1.0
    } else {
        (1.0 - pure_exp_f64(-1.0 / samples)) as f32
    }
}

#[inline]
fn ms_to_samples(time_ms: f32, sample_rate_hz: f32) -> u64 {
    if time_ms <= 0.0 {
        return 0;
    }
    let v = (time_ms as f64) * 0.001 * (sample_rate_hz as f64) + 0.5;
    if v < 0.0 {
        0
    } else if v > (u64::MAX as f64) {
        u64::MAX
    } else {
        v as u64
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn lowpass(freq_hz: f64, sample_rate_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * PI_F64 * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = pure_sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: 0.5 * one_minus_cos * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: 0.5 * one_minus_cos * inv_a0,
            a1: -2.0 * cos_w * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn highpass(freq_hz: f64, sample_rate_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * PI_F64 * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = pure_sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: 0.5 * one_plus_cos * inv_a0,
            b1: -one_plus_cos * inv_a0,
            b2: 0.5 * one_plus_cos * inv_a0,
            a1: -2.0 * cos_w * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn allpass2(freq_hz: f64, sample_rate_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * PI_F64 * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = pure_sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 - alpha) * inv_a0,
            b1: -2.0 * cos_w * inv_a0,
            b2: (1.0 + alpha) * inv_a0,
            a1: -2.0 * cos_w * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, c: BiquadCoeffs, counters: &mut NumericCounters) -> f64 {
        let out = c.b0 * input + self.z1;
        let z1_next = c.b1 * input - c.a1 * out + self.z2;
        let z2_next = c.b2 * input - c.a2 * out;
        self.z1 = sanitize_f64_state(z1_next, counters);
        self.z2 = sanitize_f64_state(z2_next, counters);
        if out.is_nan() {
            counters.nan_replaced = counters.nan_replaced.saturating_add(1);
            0.0
        } else if !out.is_finite() {
            counters.inf_replaced = counters.inf_replaced.saturating_add(1);
            0.0
        } else {
            out
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Lr4PairCoeffs {
    lp: BiquadCoeffs,
    hp: BiquadCoeffs,
    ap2: BiquadCoeffs,
}

impl Lr4PairCoeffs {
    fn new(freq_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            lp: BiquadCoeffs::lowpass(freq_hz, sample_rate_hz, BUTTERWORTH_Q),
            hp: BiquadCoeffs::highpass(freq_hz, sample_rate_hz, BUTTERWORTH_Q),
            ap2: BiquadCoeffs::allpass2(freq_hz, sample_rate_hz, BUTTERWORTH_Q),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct FourBandCrossoverCoeffs {
    low: Lr4PairCoeffs,
    mid: Lr4PairCoeffs,
    high: Lr4PairCoeffs,
}

impl FourBandCrossoverCoeffs {
    fn new(freqs: [f32; 3], sample_rate_hz: f32) -> Self {
        let sr = sample_rate_hz as f64;
        Self {
            low: Lr4PairCoeffs::new(freqs[0] as f64, sr),
            mid: Lr4PairCoeffs::new(freqs[1] as f64, sr),
            high: Lr4PairCoeffs::new(freqs[2] as f64, sr),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct FourBandCrossoverState {
    mid_lp1: BiquadState,
    mid_lp2: BiquadState,
    mid_hp1: BiquadState,
    mid_hp2: BiquadState,
    low_lp1: BiquadState,
    low_lp2: BiquadState,
    low_hp1: BiquadState,
    low_hp2: BiquadState,
    high_lp1: BiquadState,
    high_lp2: BiquadState,
    high_hp1: BiquadState,
    high_hp2: BiquadState,
    ap_high_on_low: BiquadState,
    ap_low_on_high: BiquadState,
}

impl FourBandCrossoverState {
    fn reset(&mut self) {
        self.mid_lp1.reset();
        self.mid_lp2.reset();
        self.mid_hp1.reset();
        self.mid_hp2.reset();
        self.low_lp1.reset();
        self.low_lp2.reset();
        self.low_hp1.reset();
        self.low_hp2.reset();
        self.high_lp1.reset();
        self.high_lp2.reset();
        self.high_hp1.reset();
        self.high_hp2.reset();
        self.ap_high_on_low.reset();
        self.ap_low_on_high.reset();
    }

    fn split(
        &mut self,
        input: f32,
        coeffs: &FourBandCrossoverCoeffs,
        counters: &mut NumericCounters,
    ) -> [f32; NUM_BANDS] {
        let x = input as f64;
        let low_mid = self.mid_lp1.process(x, coeffs.mid.lp, counters);
        let low_mid = self.mid_lp2.process(low_mid, coeffs.mid.lp, counters);
        let low_mid_aligned = self
            .ap_high_on_low
            .process(low_mid, coeffs.high.ap2, counters);

        let high_mid = self.mid_hp1.process(x, coeffs.mid.hp, counters);
        let high_mid = self.mid_hp2.process(high_mid, coeffs.mid.hp, counters);
        let high_mid_aligned = self
            .ap_low_on_high
            .process(high_mid, coeffs.low.ap2, counters);

        let b0 = self
            .low_lp1
            .process(low_mid_aligned, coeffs.low.lp, counters);
        let b0 = self.low_lp2.process(b0, coeffs.low.lp, counters);

        let b1 = self
            .low_hp1
            .process(low_mid_aligned, coeffs.low.hp, counters);
        let b1 = self.low_hp2.process(b1, coeffs.low.hp, counters);

        let b2 = self
            .high_lp1
            .process(high_mid_aligned, coeffs.high.lp, counters);
        let b2 = self.high_lp2.process(b2, coeffs.high.lp, counters);

        let b3 = self
            .high_hp1
            .process(high_mid_aligned, coeffs.high.hp, counters);
        let b3 = self.high_hp2.process(b3, coeffs.high.hp, counters);

        [
            sanitize_f32(b0 as f32, counters),
            sanitize_f32(b1 as f32, counters),
            sanitize_f32(b2 as f32, counters),
            sanitize_f32(b3 as f32, counters),
        ]
    }
}

#[derive(Clone, Copy, Debug)]
struct BandDerivedCoeffs {
    attack_coeff: f32,
    release_coeff: f32,
    hold_samples: u64,
    range_linear: f32,
    close_threshold_db: f32,
}

impl BandDerivedCoeffs {
    fn from_config(cfg: &BandConfig, sample_rate_hz: f32) -> Self {
        Self {
            attack_coeff: time_coeff_ms(cfg.attack_ms, sample_rate_hz),
            release_coeff: time_coeff_ms(cfg.release_ms, sample_rate_hz),
            hold_samples: ms_to_samples(cfg.hold_ms, sample_rate_hz),
            range_linear: db_to_linear(cfg.range_db),
            close_threshold_db: cfg.threshold_db - cfg.hysteresis_db,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct ChannelGateState {
    stage: GateStage,
    gain: f32,
    hold_remaining: u64,
    detector_db: f32,
}

impl Default for ChannelGateState {
    fn default() -> Self {
        Self {
            stage: GateStage::Closed,
            gain: 0.0,
            hold_remaining: 0,
            detector_db: FLOOR_DB,
        }
    }
}

impl ChannelGateState {
    fn reset(&mut self, range_linear: f32) {
        self.stage = GateStage::Closed;
        self.gain = range_linear;
        self.hold_remaining = 0;
        self.detector_db = FLOOR_DB;
    }

    fn step(
        &mut self,
        det_linear: f32,
        cfg: &BandConfig,
        derived: &BandDerivedCoeffs,
        counters: &mut NumericCounters,
    ) -> f32 {
        let level_db = linear_to_db(det_linear);
        self.detector_db = level_db;

        let target_gain = match cfg.mode {
            GateMode::Gate => self.update_gate_target(level_db, cfg, derived),
            GateMode::Expander => self.update_expander_target(level_db, cfg, derived),
        };

        let coeff = if target_gain >= self.gain {
            derived.attack_coeff
        } else {
            derived.release_coeff
        };

        let next_gain = self.gain + coeff * (target_gain - self.gain);
        let safe_gain = sanitize_f32(next_gain, counters).clamp(derived.range_linear, 1.0);
        self.gain = safe_gain;

        match self.stage {
            GateStage::Opening if abs_f64((safe_gain - 1.0) as f64) <= 1.0e-4 => {
                self.stage = GateStage::Open;
            }
            GateStage::Closing if abs_f64((safe_gain - derived.range_linear) as f64) <= 1.0e-4 => {
                self.stage = GateStage::Closed;
            }
            _ => {}
        }

        safe_gain
    }

    fn update_gate_target(
        &mut self,
        level_db: f32,
        cfg: &BandConfig,
        derived: &BandDerivedCoeffs,
    ) -> f32 {
        if level_db >= cfg.threshold_db {
            self.hold_remaining = derived.hold_samples;
            self.stage = if self.gain >= 0.999 {
                GateStage::Open
            } else {
                GateStage::Opening
            };
            return 1.0;
        }

        match self.stage {
            GateStage::Open | GateStage::Opening => {
                if level_db >= derived.close_threshold_db {
                    self.hold_remaining = derived.hold_samples;
                    self.stage = GateStage::Open;
                    1.0
                } else if derived.hold_samples > 0 {
                    self.hold_remaining = derived.hold_samples.saturating_sub(1);
                    self.stage = GateStage::Holding;
                    1.0
                } else {
                    self.stage = GateStage::Closing;
                    derived.range_linear
                }
            }
            GateStage::Holding => {
                if level_db >= derived.close_threshold_db {
                    self.hold_remaining = derived.hold_samples;
                    self.stage = GateStage::Open;
                    1.0
                } else if self.hold_remaining > 0 {
                    self.hold_remaining -= 1;
                    1.0
                } else {
                    self.stage = GateStage::Closing;
                    derived.range_linear
                }
            }
            GateStage::Closing | GateStage::Closed => {
                self.stage = if self.gain <= derived.range_linear + 1.0e-4 {
                    GateStage::Closed
                } else {
                    GateStage::Closing
                };
                derived.range_linear
            }
        }
    }

    fn update_expander_target(
        &mut self,
        level_db: f32,
        cfg: &BandConfig,
        derived: &BandDerivedCoeffs,
    ) -> f32 {
        if level_db >= cfg.threshold_db {
            self.hold_remaining = derived.hold_samples;
            self.stage = if self.gain >= 0.999 {
                GateStage::Open
            } else {
                GateStage::Opening
            };
            return 1.0;
        }

        if matches!(self.stage, GateStage::Open | GateStage::Opening)
            && level_db >= derived.close_threshold_db
        {
            self.hold_remaining = derived.hold_samples;
            return 1.0;
        }

        if self.hold_remaining > 0
            && matches!(
                self.stage,
                GateStage::Open | GateStage::Opening | GateStage::Holding
            )
        {
            self.hold_remaining -= 1;
            self.stage = GateStage::Holding;
            return 1.0;
        }

        let below_db = cfg.threshold_db - level_db;
        let expansion_db = -below_db * (cfg.ratio - 1.0);
        let clamped_db = expansion_db.clamp(cfg.range_db, 0.0);
        let target = db_to_linear(clamped_db).clamp(derived.range_linear, 1.0);
        self.stage = if target <= derived.range_linear + 1.0e-4 {
            GateStage::Closed
        } else if target > self.gain + 1.0e-4 {
            GateStage::Opening
        } else {
            GateStage::Closing
        };
        target
    }
}

pub struct MultibandExpanderGate {
    config: MultibandGateConfig,
    xover_coeffs: FourBandCrossoverCoeffs,
    main_xover: [FourBandCrossoverState; NUM_CHANNELS],
    sc_xover: [FourBandCrossoverState; NUM_CHANNELS],
    band_derived: [BandDerivedCoeffs; NUM_BANDS],
    band_states: [[ChannelGateState; NUM_CHANNELS]; NUM_BANDS],
    bypass_mix: f32,
    bypass_coeff: f32,
    counters: NumericCounters,
}

impl MultibandExpanderGate {
    pub fn new(config: MultibandGateConfig) -> Result<Self, MultibandGateError> {
        config.validate()?;
        let xover_coeffs = FourBandCrossoverCoeffs::new(config.crossover_hz, config.sample_rate_hz);
        let band_derived = [
            BandDerivedCoeffs::from_config(&config.bands[0], config.sample_rate_hz),
            BandDerivedCoeffs::from_config(&config.bands[1], config.sample_rate_hz),
            BandDerivedCoeffs::from_config(&config.bands[2], config.sample_rate_hz),
            BandDerivedCoeffs::from_config(&config.bands[3], config.sample_rate_hz),
        ];
        let mut band_states = [[ChannelGateState::default(); NUM_CHANNELS]; NUM_BANDS];
        let mut b = 0;
        while b < NUM_BANDS {
            band_states[b][0].reset(band_derived[b].range_linear);
            band_states[b][1].reset(band_derived[b].range_linear);
            b += 1;
        }
        let bypass_mix = if config.bypass { 1.0 } else { 0.0 };
        let bypass_coeff = time_coeff_ms(config.bypass_smooth_ms, config.sample_rate_hz);
        Ok(Self {
            config,
            xover_coeffs,
            main_xover: [FourBandCrossoverState::default(); NUM_CHANNELS],
            sc_xover: [FourBandCrossoverState::default(); NUM_CHANNELS],
            band_derived,
            band_states,
            bypass_mix,
            bypass_coeff,
            counters: NumericCounters::default(),
        })
    }

    pub fn config(&self) -> &MultibandGateConfig {
        &self.config
    }

    pub fn counters(&self) -> NumericCounters {
        self.counters
    }

    pub fn reset_counters(&mut self) {
        self.counters = NumericCounters::default();
    }

    pub fn reset(&mut self) {
        self.main_xover[0].reset();
        self.main_xover[1].reset();
        self.sc_xover[0].reset();
        self.sc_xover[1].reset();
        let mut b = 0;
        while b < NUM_BANDS {
            self.band_states[b][0].reset(self.band_derived[b].range_linear);
            self.band_states[b][1].reset(self.band_derived[b].range_linear);
            b += 1;
        }
        self.bypass_mix = if self.config.bypass { 1.0 } else { 0.0 };
    }

    pub fn set_config(&mut self, config: MultibandGateConfig) -> Result<(), MultibandGateError> {
        config.validate()?;
        self.xover_coeffs =
            FourBandCrossoverCoeffs::new(config.crossover_hz, config.sample_rate_hz);
        let mut b = 0;
        while b < NUM_BANDS {
            self.band_derived[b] =
                BandDerivedCoeffs::from_config(&config.bands[b], config.sample_rate_hz);
            b += 1;
        }
        self.bypass_coeff = time_coeff_ms(config.bypass_smooth_ms, config.sample_rate_hz);
        self.config = config;
        Ok(())
    }

    pub fn set_band_config(
        &mut self,
        band_index: usize,
        band: BandConfig,
    ) -> Result<(), MultibandGateError> {
        if band_index >= NUM_BANDS {
            return Err(MultibandGateError::InvalidBandIndex);
        }
        band.validate()?;
        self.config.bands[band_index] = band;
        self.band_derived[band_index] =
            BandDerivedCoeffs::from_config(&band, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_crossovers(&mut self, crossover_hz: [f32; 3]) -> Result<(), MultibandGateError> {
        validate_crossovers(self.config.sample_rate_hz, crossover_hz)?;
        self.config.crossover_hz = crossover_hz;
        self.xover_coeffs = FourBandCrossoverCoeffs::new(crossover_hz, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn set_bypass_smooth_ms(&mut self, smooth_ms: f32) -> Result<(), MultibandGateError> {
        if !smooth_ms.is_finite() || smooth_ms < MIN_TIME_MS || smooth_ms > MAX_TIME_MS {
            return Err(MultibandGateError::InvalidBypassSmoothMs);
        }
        self.config.bypass_smooth_ms = smooth_ms;
        self.bypass_coeff = time_coeff_ms(smooth_ms, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn process_frame(
        &mut self,
        left: f32,
        right: f32,
        sidechain: Option<(f32, f32)>,
    ) -> (f32, f32) {
        let dry_l = sanitize_f32(left, &mut self.counters);
        let dry_r = sanitize_f32(right, &mut self.counters);

        let main_l = self.main_xover[0].split(dry_l, &self.xover_coeffs, &mut self.counters);
        let main_r = self.main_xover[1].split(dry_r, &self.xover_coeffs, &mut self.counters);

        let (sc_l_bands, sc_r_bands) = match sidechain {
            Some((raw_sl, raw_sr)) => {
                let sl = sanitize_f32(raw_sl, &mut self.counters);
                let sr = sanitize_f32(raw_sr, &mut self.counters);
                (
                    self.sc_xover[0].split(sl, &self.xover_coeffs, &mut self.counters),
                    self.sc_xover[1].split(sr, &self.xover_coeffs, &mut self.counters),
                )
            }
            None => (main_l, main_r),
        };

        let mut wet_l = 0.0_f32;
        let mut wet_r = 0.0_f32;
        let mut b = 0;
        while b < NUM_BANDS {
            let band_cfg = &self.config.bands[b];
            if !band_cfg.enabled {
                wet_l += main_l[b];
                wet_r += main_r[b];
                b += 1;
                continue;
            }
            let use_ext = band_cfg.use_external_sidechain && sidechain.is_some();
            let det_l = if use_ext {
                sc_l_bands[b].abs()
            } else {
                main_l[b].abs()
            };
            let det_r = if use_ext {
                sc_r_bands[b].abs()
            } else {
                main_r[b].abs()
            };
            let det_max = if det_l > det_r { det_l } else { det_r };
            let link = band_cfg.stereo_link;
            let eff_l = det_l + link * (det_max - det_l);
            let eff_r = det_r + link * (det_max - det_r);
            let derived = &self.band_derived[b];
            let gain_l = self.band_states[b][0].step(eff_l, band_cfg, derived, &mut self.counters);
            let gain_r = self.band_states[b][1].step(eff_r, band_cfg, derived, &mut self.counters);
            wet_l += main_l[b] * gain_l;
            wet_r += main_r[b] * gain_r;
            b += 1;
        }

        let target_bypass = if self.config.bypass { 1.0 } else { 0.0 };
        self.bypass_mix += self.bypass_coeff * (target_bypass - self.bypass_mix);
        self.bypass_mix = sanitize_f32(self.bypass_mix, &mut self.counters).clamp(0.0, 1.0);

        let mix = self.bypass_mix;
        let out_l = wet_l * (1.0 - mix) + dry_l * mix;
        let out_r = wet_r * (1.0 - mix) + dry_r * mix;
        (
            sanitize_f32(out_l, &mut self.counters),
            sanitize_f32(out_r, &mut self.counters),
        )
    }

    pub fn process_interleaved_in_place(
        &mut self,
        buffer: &mut [f32],
        sidechain: Option<&[f32]>,
    ) -> Result<(), MultibandGateError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(MultibandGateError::InvalidBufferLength);
        }
        if let Some(sc) = sidechain {
            if sc.len() != buffer.len() {
                return Err(MultibandGateError::InvalidSidechainLength);
            }
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let sc_pair = sidechain.map(|sc| (sc[idx], sc[idx + 1]));
            let (out_l, out_r) = self.process_frame(buffer[idx], buffer[idx + 1], sc_pair);
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }

    pub fn process_planar(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        sidechain: Option<(&[f32], &[f32])>,
    ) -> Result<(), MultibandGateError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(MultibandGateError::InvalidBufferLength);
        }
        if let Some((sl, sr)) = sidechain {
            if sl.len() != len || sr.len() != len {
                return Err(MultibandGateError::InvalidSidechainLength);
            }
        }
        let mut i = 0;
        while i < len {
            let sc_pair = sidechain.map(|(sl, sr)| (sl[i], sr[i]));
            let (l, r) = self.process_frame(in_l[i], in_r[i], sc_pair);
            out_l[i] = l;
            out_r[i] = r;
            i += 1;
        }
        Ok(())
    }

    pub fn snapshot(&self) -> ProcessorSnapshot {
        let mut bands = [BandTelemetry::default(); NUM_BANDS];
        let mut b = 0;
        while b < NUM_BANDS {
            let g0 = self.band_states[b][0].gain;
            let g1 = self.band_states[b][1].gain;
            bands[b] = BandTelemetry {
                stage: [self.band_states[b][0].stage, self.band_states[b][1].stage],
                gain_reduction_db: [linear_to_db(g0), linear_to_db(g1)],
                detector_db: [
                    self.band_states[b][0].detector_db,
                    self.band_states[b][1].detector_db,
                ],
            };
            b += 1;
        }
        ProcessorSnapshot {
            bands,
            bypass_mix: self.bypass_mix,
            counters: self.counters,
        }
    }
}

#[cfg(test)]
mod tests;
