use core::f64::consts::PI;
use core::fmt;

pub const BAND_COUNT: usize = 4;
pub const SPLIT_COUNT: usize = 3;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const MIN_CROSSOVER_HZ: f64 = 20.0;
pub const MIN_SPLIT_SEPARATION_HZ: f64 = 20.0;
pub const MAX_NYQUIST_RATIO: f64 = 0.45;
pub const MIN_STATIC_GAIN_DB: f32 = -24.0;
pub const MAX_STATIC_GAIN_DB: f32 = 24.0;
pub const MIN_THRESHOLD_DB: f32 = -60.0;
pub const MAX_THRESHOLD_DB: f32 = 0.0;
pub const MIN_RATIO: f32 = 1.0;
pub const MAX_RATIO: f32 = 20.0;
pub const MIN_KNEE_DB: f32 = 0.0;
pub const MAX_KNEE_DB: f32 = 24.0;
pub const MIN_ATTACK_MS: f32 = 0.1;
pub const MAX_ATTACK_MS: f32 = 500.0;
pub const MIN_RELEASE_MS: f32 = 1.0;
pub const MAX_RELEASE_MS: f32 = 2_000.0;
pub const MIN_GAIN_SMOOTH_MS: f32 = 0.1;
pub const MAX_GAIN_SMOOTH_MS: f32 = 200.0;
pub const MIN_MAX_REDUCTION_DB: f32 = 0.0;
pub const MAX_MAX_REDUCTION_DB: f32 = 24.0;
pub const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
pub const STANDARD_SAMPLE_RATES_HZ: [f64; 5] = [44_100.0, 48_000.0, 88_200.0, 96_000.0, 192_000.0];

const DENORMAL_FLOOR_F32: f32 = 1.0e-20;
const DENORMAL_FLOOR_F64: f64 = 1.0e-30;
const DB_FLOOR_F32: f32 = -120.0;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MultibandMsEqError {
    InvalidSampleRate,
    InvalidCrossoverFrequency,
    CrossoverNotStrictlyAscending,
    CrossoverAboveNyquistLimit,
    InvalidStaticGainDb,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidGainSmoothMs,
    InvalidMaxReductionDb,
    MismatchedChannelLength,
    InvalidBandIndex,
}

impl MultibandMsEqError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在八千赫兹至三十八万四千赫兹之间",
            Self::InvalidCrossoverFrequency => "分频点频率无效，必须是有限正数且不低于二十赫兹",
            Self::CrossoverNotStrictlyAscending => "分频点必须严格递增且相邻间距不小于二十赫兹",
            Self::CrossoverAboveNyquistLimit => "分频点超出奈奎斯特安全上限",
            Self::InvalidStaticGainDb => "静态频段增益超出允许范围",
            Self::InvalidThresholdDb => "压缩阈值超出允许范围",
            Self::InvalidRatio => "压缩比率超出允许范围",
            Self::InvalidKneeDb => "软膝宽度超出允许范围",
            Self::InvalidAttackMs => "起音时间超出允许范围",
            Self::InvalidReleaseMs => "释放时间超出允许范围",
            Self::InvalidGainSmoothMs => "增益平滑时间超出允许范围",
            Self::InvalidMaxReductionDb => "最大增益衰减量超出允许范围",
            Self::MismatchedChannelLength => "左右声道缓冲区长度不一致",
            Self::InvalidBandIndex => "频段索引越界，仅支持零至三",
        }
    }
}

impl fmt::Display for MultibandMsEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[inline]
pub fn sanitize_f32(sample: f32) -> (f32, bool) {
    if !sample.is_finite() || sample.is_subnormal() || sample.abs() < DENORMAL_FLOOR_F32 {
        (0.0, sample != 0.0)
    } else if sample == 0.0 {
        (0.0, false)
    } else {
        (sample, false)
    }
}

#[inline]
pub fn sanitize_f64(sample: f64) -> (f64, bool) {
    if !sample.is_finite() || sample.is_subnormal() || sample.abs() < DENORMAL_FLOOR_F64 {
        (0.0, sample != 0.0)
    } else if sample == 0.0 {
        (0.0, false)
    } else {
        (sample, false)
    }
}

#[inline]
pub fn linear_to_db(linear: f32) -> f32 {
    let (clean, _) = sanitize_f32(linear.abs());
    if clean <= 1.0e-6 {
        DB_FLOOR_F32
    } else {
        (20.0 * clean.log10()).max(DB_FLOOR_F32)
    }
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    let (clean, _) = sanitize_f32(db);
    if clean <= DB_FLOOR_F32 {
        0.0
    } else {
        10.0_f32.powf(clean / 20.0)
    }
}

#[inline]
pub fn ms_encode(left: f32, right: f32) -> (f32, f32) {
    (0.5 * (left + right), 0.5 * (left - right))
}

#[inline]
pub fn ms_decode(mid: f32, side: f32) -> (f32, f32) {
    (mid + side, mid - side)
}

#[inline]
pub fn soft_knee_gain_reduction_db(
    input_db: f32,
    threshold_db: f32,
    ratio: f32,
    knee_db: f32,
    max_reduction_db: f32,
) -> f32 {
    let (clean_in, _) = sanitize_f32(input_db);
    let safe_ratio = ratio.clamp(MIN_RATIO, MAX_RATIO);
    if safe_ratio <= 1.0 + 1.0e-6 || max_reduction_db <= 0.0 {
        return 0.0;
    }
    let safe_knee = knee_db.clamp(MIN_KNEE_DB, MAX_KNEE_DB);
    let slope = 1.0 - 1.0 / safe_ratio;
    let delta = clean_in - threshold_db;
    let raw_reduction = if safe_knee <= 1.0e-4 {
        if delta > 0.0 { delta * slope } else { 0.0 }
    } else {
        let half_knee = 0.5 * safe_knee;
        if delta <= -half_knee {
            0.0
        } else if delta >= half_knee {
            delta * slope
        } else {
            let x = delta + half_knee;
            slope * x * x / (2.0 * safe_knee)
        }
    };
    let (clean_gr, _) = sanitize_f32(raw_reduction);
    clean_gr.clamp(
        0.0,
        max_reduction_db.clamp(MIN_MAX_REDUCTION_DB, MAX_MAX_REDUCTION_DB),
    )
}

#[inline]
pub fn fnv1a_update_u64(hash: u64, bytes: &[u8]) -> u64 {
    let mut acc = hash;
    let mut idx = 0;
    while idx < bytes.len() {
        acc ^= u64::from(bytes[idx]);
        acc = acc.wrapping_mul(FNV1A_PRIME);
        idx += 1;
    }
    acc
}

#[inline]
pub fn fnv1a_update_f32(hash: u64, sample: f32) -> u64 {
    let (clean, _) = sanitize_f32(sample);
    fnv1a_update_u64(hash, &clean.to_bits().to_le_bytes())
}

pub fn fnv1a_digest_stereo(left: &[f32], right: &[f32]) -> Result<u64, MultibandMsEqError> {
    if left.len() != right.len() {
        return Err(MultibandMsEqError::MismatchedChannelLength);
    }
    let mut hash = FNV1A_OFFSET_BASIS;
    let mut idx = 0;
    while idx < left.len() {
        hash = fnv1a_update_f32(hash, left[idx]);
        hash = fnv1a_update_f32(hash, right[idx]);
        idx += 1;
    }
    Ok(hash)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelBandParams {
    pub enabled: bool,
    pub muted: bool,
    pub static_gain_db: f32,
    pub threshold_db: f32,
    pub ratio: f32,
    pub knee_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub gain_smooth_ms: f32,
    pub max_reduction_db: f32,
}

impl Default for ChannelBandParams {
    fn default() -> Self {
        Self {
            enabled: true,
            muted: false,
            static_gain_db: 0.0,
            threshold_db: -18.0,
            ratio: 2.0,
            knee_db: 6.0,
            attack_ms: 10.0,
            release_ms: 120.0,
            gain_smooth_ms: 12.0,
            max_reduction_db: 12.0,
        }
    }
}

impl ChannelBandParams {
    pub fn validate(&self) -> Result<(), MultibandMsEqError> {
        if !self.static_gain_db.is_finite()
            || self.static_gain_db < MIN_STATIC_GAIN_DB
            || self.static_gain_db > MAX_STATIC_GAIN_DB
        {
            return Err(MultibandMsEqError::InvalidStaticGainDb);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(MultibandMsEqError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(MultibandMsEqError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB {
            return Err(MultibandMsEqError::InvalidKneeDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(MultibandMsEqError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(MultibandMsEqError::InvalidReleaseMs);
        }
        if !self.gain_smooth_ms.is_finite()
            || self.gain_smooth_ms < MIN_GAIN_SMOOTH_MS
            || self.gain_smooth_ms > MAX_GAIN_SMOOTH_MS
        {
            return Err(MultibandMsEqError::InvalidGainSmoothMs);
        }
        if !self.max_reduction_db.is_finite()
            || self.max_reduction_db < MIN_MAX_REDUCTION_DB
            || self.max_reduction_db > MAX_MAX_REDUCTION_DB
        {
            return Err(MultibandMsEqError::InvalidMaxReductionDb);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandConfig {
    pub mid: ChannelBandParams,
    pub side: ChannelBandParams,
}

impl Default for BandConfig {
    fn default() -> Self {
        Self {
            mid: ChannelBandParams::default(),
            side: ChannelBandParams::default(),
        }
    }
}

impl BandConfig {
    pub fn validate(&self) -> Result<(), MultibandMsEqError> {
        self.mid.validate()?;
        self.side.validate()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MultibandMsEqConfig {
    pub crossover_hz: [f64; SPLIT_COUNT],
    pub bands: [BandConfig; BAND_COUNT],
    pub bypass: bool,
}

impl Default for MultibandMsEqConfig {
    fn default() -> Self {
        Self {
            crossover_hz: [120.0, 1_200.0, 6_500.0],
            bands: [BandConfig::default(); BAND_COUNT],
            bypass: false,
        }
    }
}

impl MultibandMsEqConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), MultibandMsEqError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_crossovers(self.crossover_hz, sample_rate_hz)?;
        let mut idx = 0;
        while idx < BAND_COUNT {
            self.bands[idx].validate()?;
            idx += 1;
        }
        Ok(())
    }
}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), MultibandMsEqError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(MultibandMsEqError::InvalidSampleRate);
    }
    Ok(())
}

pub fn validate_crossovers(
    crossover_hz: [f64; SPLIT_COUNT],
    sample_rate_hz: f64,
) -> Result<(), MultibandMsEqError> {
    let max_hz = sample_rate_hz * MAX_NYQUIST_RATIO;
    let mut idx = 0;
    while idx < SPLIT_COUNT {
        let freq = crossover_hz[idx];
        if !freq.is_finite() || freq < MIN_CROSSOVER_HZ {
            return Err(MultibandMsEqError::InvalidCrossoverFrequency);
        }
        if freq > max_hz {
            return Err(MultibandMsEqError::CrossoverAboveNyquistLimit);
        }
        if idx > 0 && freq < crossover_hz[idx - 1] + MIN_SPLIT_SEPARATION_HZ {
            return Err(MultibandMsEqError::CrossoverNotStrictlyAscending);
        }
        idx += 1;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn butterworth_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * INV_SQRT_2);
        let norm = 1.0 / (1.0 + alpha);
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: 0.5 * one_minus_cos * norm,
            b1: one_minus_cos * norm,
            b2: 0.5 * one_minus_cos * norm,
            a1: -2.0 * cos_w * norm,
            a2: (1.0 - alpha) * norm,
        }
    }

    fn butterworth_highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * INV_SQRT_2);
        let norm = 1.0 / (1.0 + alpha);
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: 0.5 * one_plus_cos * norm,
            b1: -one_plus_cos * norm,
            b2: 0.5 * one_plus_cos * norm,
            a1: -2.0 * cos_w * norm,
            a2: (1.0 - alpha) * norm,
        }
    }

    fn butterworth_allpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * INV_SQRT_2);
        let norm = 1.0 / (1.0 + alpha);
        Self {
            b0: (1.0 - alpha) * norm,
            b1: -2.0 * cos_w * norm,
            b2: 1.0,
            a1: -2.0 * cos_w * norm,
            a2: (1.0 - alpha) * norm,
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
    fn process(&mut self, coeffs: &BiquadCoeffs, input: f64, sanitized: &mut u64) -> f64 {
        let (x, fx) = sanitize_f64(input);
        if fx {
            *sanitized = sanitized.saturating_add(1);
        }
        let y_raw = coeffs.b0 * x + self.z1;
        let z1_raw = coeffs.b1 * x - coeffs.a1 * y_raw + self.z2;
        let z2_raw = coeffs.b2 * x - coeffs.a2 * y_raw;
        let (y, fy) = sanitize_f64(y_raw);
        let (nz1, f1) = sanitize_f64(z1_raw);
        let (nz2, f2) = sanitize_f64(z2_raw);
        self.z1 = nz1;
        self.z2 = nz2;
        if fy || f1 || f2 {
            *sanitized = sanitized.saturating_add(1);
        }
        y
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Lr4PairState {
    lp_a: BiquadState,
    lp_b: BiquadState,
    hp_a: BiquadState,
    hp_b: BiquadState,
}

impl Lr4PairState {
    #[inline]
    fn reset(&mut self) {
        self.lp_a.reset();
        self.lp_b.reset();
        self.hp_a.reset();
        self.hp_b.reset();
    }

    #[inline]
    fn split(
        &mut self,
        lp_coeffs: &BiquadCoeffs,
        hp_coeffs: &BiquadCoeffs,
        input: f64,
        sanitized: &mut u64,
    ) -> (f64, f64) {
        let low1 = self.lp_a.process(lp_coeffs, input, sanitized);
        let low2 = self.lp_b.process(lp_coeffs, low1, sanitized);
        let high1 = self.hp_a.process(hp_coeffs, input, sanitized);
        let high2 = self.hp_b.process(hp_coeffs, high1, sanitized);
        (low2, high2)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct CrossoverCoeffs {
    lp: [BiquadCoeffs; SPLIT_COUNT],
    hp: [BiquadCoeffs; SPLIT_COUNT],
    ap_low: BiquadCoeffs,
    ap_high: BiquadCoeffs,
}

impl CrossoverCoeffs {
    fn from_splits(crossover_hz: [f64; SPLIT_COUNT], sample_rate_hz: f64) -> Self {
        let mut lp = [BiquadCoeffs::default(); SPLIT_COUNT];
        let mut hp = [BiquadCoeffs::default(); SPLIT_COUNT];
        let mut idx = 0;
        while idx < SPLIT_COUNT {
            lp[idx] = BiquadCoeffs::butterworth_lowpass(crossover_hz[idx], sample_rate_hz);
            hp[idx] = BiquadCoeffs::butterworth_highpass(crossover_hz[idx], sample_rate_hz);
            idx += 1;
        }
        Self {
            lp,
            hp,
            ap_low: BiquadCoeffs::butterworth_allpass(crossover_hz[2], sample_rate_hz),
            ap_high: BiquadCoeffs::butterworth_allpass(crossover_hz[0], sample_rate_hz),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct CrossoverChannelState {
    split_mid: Lr4PairState,
    split_low: Lr4PairState,
    split_high: Lr4PairState,
    ap_low: BiquadState,
    ap_high: BiquadState,
}

impl CrossoverChannelState {
    #[inline]
    fn reset(&mut self) {
        self.split_mid.reset();
        self.split_low.reset();
        self.split_high.reset();
        self.ap_low.reset();
        self.ap_high.reset();
    }

    #[inline]
    fn split4(
        &mut self,
        coeffs: &CrossoverCoeffs,
        input: f32,
        sanitized: &mut u64,
    ) -> [f32; BAND_COUNT] {
        let (x, fx) = sanitize_f32(input);
        if fx {
            *sanitized = sanitized.saturating_add(1);
        }
        let (low_branch, high_branch) =
            self.split_mid
                .split(&coeffs.lp[1], &coeffs.hp[1], f64::from(x), sanitized);
        let low_aligned = self.ap_low.process(&coeffs.ap_low, low_branch, sanitized);
        let high_aligned = self
            .ap_high
            .process(&coeffs.ap_high, high_branch, sanitized);
        let (b0, b1) = self
            .split_low
            .split(&coeffs.lp[0], &coeffs.hp[0], low_aligned, sanitized);
        let (b2, b3) = self
            .split_high
            .split(&coeffs.lp[2], &coeffs.hp[2], high_aligned, sanitized);
        [b0 as f32, b1 as f32, b2 as f32, b3 as f32]
    }
}

#[inline]
fn time_ms_to_coeff(time_ms: f32, sample_rate_hz: f64) -> f32 {
    let clamped_ms = f64::from(time_ms.max(0.05));
    let tau_samples = (clamped_ms * 0.001) * sample_rate_hz;
    if tau_samples <= 1.0e-6 {
        0.0
    } else {
        (-1.0 / tau_samples).exp() as f32
    }
}

#[derive(Clone, Copy, Debug)]
struct DynamicChannelState {
    envelope: f32,
    smoothed_gain_db: f32,
    attack_coeff: f32,
    release_coeff: f32,
    smooth_coeff: f32,
    last_gain_reduction_db: f32,
}

impl Default for DynamicChannelState {
    fn default() -> Self {
        Self {
            envelope: 0.0,
            smoothed_gain_db: 0.0,
            attack_coeff: 0.99,
            release_coeff: 0.999,
            smooth_coeff: 0.99,
            last_gain_reduction_db: 0.0,
        }
    }
}

impl DynamicChannelState {
    fn update_coeffs(&mut self, params: &ChannelBandParams, sample_rate_hz: f64) {
        self.attack_coeff = time_ms_to_coeff(params.attack_ms, sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(params.release_ms, sample_rate_hz);
        self.smooth_coeff = time_ms_to_coeff(params.gain_smooth_ms, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.envelope = 0.0;
        self.smoothed_gain_db = 0.0;
        self.last_gain_reduction_db = 0.0;
    }

    #[inline]
    fn process(&mut self, sample: f32, params: &ChannelBandParams, sanitized: &mut u64) -> f32 {
        let (clean_in, fx) = sanitize_f32(sample);
        if fx {
            *sanitized = sanitized.saturating_add(1);
        }
        let rect = clean_in.abs();
        let coeff = if rect > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let (env, fenv) = sanitize_f32(coeff * self.envelope + (1.0 - coeff) * rect);
        if fenv {
            *sanitized = sanitized.saturating_add(1);
        }
        self.envelope = env;

        let target_gain_db = if !params.enabled {
            0.0
        } else {
            let level_db = linear_to_db(self.envelope);
            let gr_db = soft_knee_gain_reduction_db(
                level_db,
                params.threshold_db,
                params.ratio,
                params.knee_db,
                params.max_reduction_db,
            );
            self.last_gain_reduction_db = gr_db;
            params.static_gain_db - gr_db
        };

        let (sm_gain_db, fg) = sanitize_f32(
            self.smooth_coeff * self.smoothed_gain_db + (1.0 - self.smooth_coeff) * target_gain_db,
        );
        if fg {
            *sanitized = sanitized.saturating_add(1);
        }
        self.smoothed_gain_db = sm_gain_db;

        if params.muted {
            return 0.0;
        }
        if !params.enabled && self.smoothed_gain_db.abs() < 1.0e-5 {
            self.last_gain_reduction_db = 0.0;
            return clean_in;
        }
        let gain_lin = db_to_linear(self.smoothed_gain_db);
        let (out, fout) = sanitize_f32(clean_in * gain_lin);
        if fout {
            *sanitized = sanitized.saturating_add(1);
        }
        out
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MultibandMsEqTelemetry {
    pub mid_gain_reduction_db: [f32; BAND_COUNT],
    pub side_gain_reduction_db: [f32; BAND_COUNT],
    pub mid_smoothed_gain_db: [f32; BAND_COUNT],
    pub side_smoothed_gain_db: [f32; BAND_COUNT],
    pub sanitized_sample_count: u64,
    pub processed_frames: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct MultibandMsEqProcessor {
    sample_rate_hz: f64,
    config: MultibandMsEqConfig,
    crossover_coeffs: CrossoverCoeffs,
    mid_xover: CrossoverChannelState,
    side_xover: CrossoverChannelState,
    mid_bands: [DynamicChannelState; BAND_COUNT],
    side_bands: [DynamicChannelState; BAND_COUNT],
    sanitized_sample_count: u64,
    processed_frames: u64,
}

impl MultibandMsEqProcessor {
    pub fn new(
        sample_rate_hz: f64,
        config: MultibandMsEqConfig,
    ) -> Result<Self, MultibandMsEqError> {
        config.validate(sample_rate_hz)?;
        let crossover_coeffs = CrossoverCoeffs::from_splits(config.crossover_hz, sample_rate_hz);
        let mut proc = Self {
            sample_rate_hz,
            config,
            crossover_coeffs,
            mid_xover: CrossoverChannelState::default(),
            side_xover: CrossoverChannelState::default(),
            mid_bands: [DynamicChannelState::default(); BAND_COUNT],
            side_bands: [DynamicChannelState::default(); BAND_COUNT],
            sanitized_sample_count: 0,
            processed_frames: 0,
        };
        proc.refresh_dynamic_coeffs();
        Ok(proc)
    }

    fn refresh_dynamic_coeffs(&mut self) {
        let mut idx = 0;
        while idx < BAND_COUNT {
            self.mid_bands[idx].update_coeffs(&self.config.bands[idx].mid, self.sample_rate_hz);
            self.side_bands[idx].update_coeffs(&self.config.bands[idx].side, self.sample_rate_hz);
            idx += 1;
        }
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn config(&self) -> &MultibandMsEqConfig {
        &self.config
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), MultibandMsEqError> {
        self.config.validate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.crossover_coeffs =
            CrossoverCoeffs::from_splits(self.config.crossover_hz, sample_rate_hz);
        self.refresh_dynamic_coeffs();
        self.reset();
        Ok(())
    }

    pub fn set_config(&mut self, config: MultibandMsEqConfig) -> Result<(), MultibandMsEqError> {
        config.validate(self.sample_rate_hz)?;
        let crossover_changed = config.crossover_hz != self.config.crossover_hz;
        self.config = config;
        if crossover_changed {
            self.crossover_coeffs =
                CrossoverCoeffs::from_splits(self.config.crossover_hz, self.sample_rate_hz);
        }
        self.refresh_dynamic_coeffs();
        Ok(())
    }

    pub fn set_band_config(
        &mut self,
        band_index: usize,
        band_config: BandConfig,
    ) -> Result<(), MultibandMsEqError> {
        if band_index >= BAND_COUNT {
            return Err(MultibandMsEqError::InvalidBandIndex);
        }
        band_config.validate()?;
        self.config.bands[band_index] = band_config;
        self.mid_bands[band_index].update_coeffs(&band_config.mid, self.sample_rate_hz);
        self.side_bands[band_index].update_coeffs(&band_config.side, self.sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.mid_xover.reset();
        self.side_xover.reset();
        let mut idx = 0;
        while idx < BAND_COUNT {
            self.mid_bands[idx].reset();
            self.side_bands[idx].reset();
            idx += 1;
        }
        self.sanitized_sample_count = 0;
        self.processed_frames = 0;
    }

    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (clean_l, fl) = sanitize_f32(left);
        let (clean_r, fr) = sanitize_f32(right);
        if fl {
            self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
        }
        if fr {
            self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
        }
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.bypass {
            return (clean_l, clean_r);
        }

        let (mid_in, side_in) = ms_encode(clean_l, clean_r);
        let mid_split = self.mid_xover.split4(
            &self.crossover_coeffs,
            mid_in,
            &mut self.sanitized_sample_count,
        );
        let side_split = self.side_xover.split4(
            &self.crossover_coeffs,
            side_in,
            &mut self.sanitized_sample_count,
        );

        let mut mid_sum = 0.0_f32;
        let mut side_sum = 0.0_f32;
        let mut idx = 0;
        while idx < BAND_COUNT {
            mid_sum += self.mid_bands[idx].process(
                mid_split[idx],
                &self.config.bands[idx].mid,
                &mut self.sanitized_sample_count,
            );
            side_sum += self.side_bands[idx].process(
                side_split[idx],
                &self.config.bands[idx].side,
                &mut self.sanitized_sample_count,
            );
            idx += 1;
        }

        let (raw_out_l, raw_out_r) = ms_decode(mid_sum, side_sum);
        let (out_l, fol) = sanitize_f32(raw_out_l);
        let (out_r, for_) = sanitize_f32(raw_out_r);
        if fol {
            self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
        }
        if for_ {
            self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
        }
        (out_l, out_r)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), MultibandMsEqError> {
        if left.len() != right.len() {
            return Err(MultibandMsEqError::MismatchedChannelLength);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> MultibandMsEqTelemetry {
        let mut mid_gr = [0.0_f32; BAND_COUNT];
        let mut side_gr = [0.0_f32; BAND_COUNT];
        let mut mid_sm = [0.0_f32; BAND_COUNT];
        let mut side_sm = [0.0_f32; BAND_COUNT];
        let mut idx = 0;
        while idx < BAND_COUNT {
            mid_gr[idx] = self.mid_bands[idx].last_gain_reduction_db;
            side_gr[idx] = self.side_bands[idx].last_gain_reduction_db;
            mid_sm[idx] = self.mid_bands[idx].smoothed_gain_db;
            side_sm[idx] = self.side_bands[idx].smoothed_gain_db;
            idx += 1;
        }
        MultibandMsEqTelemetry {
            mid_gain_reduction_db: mid_gr,
            side_gain_reduction_db: side_gr,
            mid_smoothed_gain_db: mid_sm,
            side_smoothed_gain_db: side_sm,
            sanitized_sample_count: self.sanitized_sample_count,
            processed_frames: self.processed_frames,
        }
    }
}

pub fn compute_multirate_digest(
    config: MultibandMsEqConfig,
    frames: usize,
) -> Result<[u64; STANDARD_SAMPLE_RATES_HZ.len()], MultibandMsEqError> {
    let mut digests = [0_u64; STANDARD_SAMPLE_RATES_HZ.len()];
    let mut sr_idx = 0;
    while sr_idx < STANDARD_SAMPLE_RATES_HZ.len() {
        let sr = STANDARD_SAMPLE_RATES_HZ[sr_idx];
        let mut proc = MultibandMsEqProcessor::new(sr, config)?;
        let mut hash = FNV1A_OFFSET_BASIS;
        let mut frame = 0;
        while frame < frames {
            let t = frame as f64 / sr;
            let low = (2.0 * PI * 65.0 * t).sin() as f32 * 0.45;
            let mid = (2.0 * PI * 880.0 * t).sin() as f32 * 0.30;
            let high = (2.0 * PI * 9_000.0 * t).sin() as f32 * 0.20;
            let left = low + mid + high;
            let right = low - mid * 0.5 + high;
            let (out_l, out_r) = proc.process_frame(left, right);
            hash = fnv1a_update_f32(hash, out_l);
            hash = fnv1a_update_f32(hash, out_r);
            frame += 1;
        }
        digests[sr_idx] = hash;
        sr_idx += 1;
    }
    Ok(digests)
}

#[cfg(test)]
mod tests;
