use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;

const MIN_CROSSOVER_HZ: f64 = 35.0;
const MAX_CROSSOVER_HZ: f64 = 300.0;
const DEFAULT_CROSSOVER_HZ: f64 = 110.0;

const MIN_LOW_CUT_HZ: f64 = 15.0;
const MAX_LOW_CUT_HZ: f64 = 80.0;
const DEFAULT_LOW_CUT_HZ: f64 = 28.0;

const MIN_DRIVE: f64 = 0.25;
const MAX_DRIVE: f64 = 12.0;
const DEFAULT_DRIVE: f64 = 2.0;

const MIN_CEILING_DB: f64 = -12.0;
const MAX_CEILING_DB: f64 = 0.0;
const DEFAULT_CEILING_DB: f64 = -0.3;

const DEFAULT_DRY_MIX: f32 = 1.0;
const DEFAULT_WET_MIX: f32 = 0.35;
const DEFAULT_HARMONIC_MIX: f32 = 0.5;
const DEFAULT_SUB_OCTAVE_LEVEL: f32 = 0.3;

const BUTTERWORTH_Q: f64 = 0.707_106_781_186_547_6;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const DENORMAL_THRESHOLD_F64: f64 = 1.0e-24;
const DENORMAL_THRESHOLD_F32: f32 = 1.0e-20;
const EPSILON_F64: f64 = 1.0e-12;
const NYQUIST_RATIO: f64 = 0.45;
const DC_BLOCKER_POLE: f64 = 0.995;
const ENVELOPE_ATTACK_MS: f64 = 2.0;
const ENVELOPE_RELEASE_MS: f64 = 60.0;
const SOFT_CLIP_KNEE_START: f64 = 0.8;
const LIMITER_DB_FLOOR: f64 = -120.0;

#[inline]
fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

#[inline]
fn abs_f32(value: f32) -> f32 {
    if value < 0.0 { -value } else { value }
}

#[inline]
fn sanitize_f64(value: f64) -> (f64, bool) {
    if !value.is_finite() {
        (0.0, true)
    } else if abs_f64(value) < DENORMAL_THRESHOLD_F64 {
        (0.0, false)
    } else {
        (value, false)
    }
}

#[inline]
fn sanitize_f32(value: f32) -> (f32, bool) {
    if !value.is_finite() {
        (0.0, true)
    } else if abs_f32(value) < DENORMAL_THRESHOLD_F32 {
        (0.0, false)
    } else {
        (value, false)
    }
}

#[inline]
fn flush_denormal_f64(value: f64) -> f64 {
    if !value.is_finite() || abs_f64(value) < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        value
    }
}

#[inline]
fn clamp_f64(value: f64, low: f64, high: f64) -> f64 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

fn sqrt_f64(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    let mut scaled = value;
    let mut shift = 0_i32;
    while scaled >= 4.0 {
        scaled *= 0.25;
        shift += 1;
    }
    while scaled < 0.25 {
        scaled *= 4.0;
        shift -= 1;
    }
    let mut guess = 0.5 * (scaled + 1.0);
    let mut i = 0_u8;
    while i < 8 {
        guess = 0.5 * (guess + scaled / guess);
        i += 1;
    }
    let mut factor = 1.0;
    if shift > 0 {
        let mut s = 0_i32;
        while s < shift {
            factor *= 2.0;
            s += 1;
        }
    } else if shift < 0 {
        let mut s = 0_i32;
        while s < -shift {
            factor *= 0.5;
            s += 1;
        }
    }
    guess * factor
}

fn reduce_angle(angle: f64) -> f64 {
    if !angle.is_finite() {
        return 0.0;
    }
    let wraps = (angle / TAU) as i64;
    let mut reduced = angle - (wraps as f64) * TAU;
    while reduced > PI {
        reduced -= TAU;
    }
    while reduced < -PI {
        reduced += TAU;
    }
    reduced
}

fn sin_f64(angle: f64) -> f64 {
    let mut x = reduce_angle(angle);
    if x > PI * 0.5 {
        x = PI - x;
    } else if x < -PI * 0.5 {
        x = -PI - x;
    }
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1_u32;
    while n <= 10 {
        let d1 = (2 * n) as f64;
        let d2 = (2 * n + 1) as f64;
        term *= -x2 / (d1 * d2);
        sum += term;
        n += 1;
    }
    sum
}

fn cos_f64(angle: f64) -> f64 {
    sin_f64(angle + PI * 0.5)
}

fn tan_f64(angle: f64) -> f64 {
    let c = cos_f64(angle);
    let safe_c = if abs_f64(c) < EPSILON_F64 {
        if c < 0.0 { -EPSILON_F64 } else { EPSILON_F64 }
    } else {
        c
    };
    sin_f64(angle) / safe_c
}

fn exp_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return if value > 0.0 { f64::MAX } else { 0.0 };
    }
    let clamped = clamp_f64(value, -700.0, 700.0);
    let k = if clamped >= 0.0 {
        (clamped / LN_2 + 0.5) as i32
    } else {
        (clamped / LN_2 - 0.5) as i32
    };
    let r = clamped - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1_u32;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let mut scale = 1.0;
    if k > 0 {
        let mut i = 0_i32;
        while i < k {
            scale *= 2.0;
            i += 1;
        }
    } else if k < 0 {
        let mut i = 0_i32;
        while i < -k {
            scale *= 0.5;
            i += 1;
        }
    }
    sum * scale
}

fn ln_f64(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return -700.0;
    }
    let mut m = value;
    let mut k = 0_i32;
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
    let mut sum = t;
    let mut n = 1_u32;
    while n <= 12 {
        term *= t2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    2.0 * sum + (k as f64) * LN_2
}

#[inline]
fn tanh_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return if value > 0.0 { 1.0 } else { -1.0 };
    }
    if value > 18.0 {
        return 1.0;
    }
    if value < -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * value);
    (e2x - 1.0) / (e2x + 1.0)
}

#[inline]
fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

#[inline]
fn linear_to_db_f64(linear: f64) -> f64 {
    let safe = abs_f64(linear);
    if safe < EPSILON_F64 {
        LIMITER_DB_FLOOR
    } else {
        let db = 20.0 * ln_f64(safe) / LN_10;
        if db < LIMITER_DB_FLOOR {
            LIMITER_DB_FLOOR
        } else {
            db
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubHarmonicMode {
    HalfWaveDoubler,
    FullWaveDoubler,
    SubOctaveDivider,
    HybridBlend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubBassEnhancerError {
    InvalidSampleRate,
    InvalidCrossoverFrequency,
    InvalidLowCutFrequency,
    InvalidDrive,
    InvalidCeilingDb,
    InvalidDryMix,
    InvalidWetMix,
    InvalidHarmonicMix,
    InvalidSubOctaveLevel,
    BufferLengthMismatch,
}

impl SubBassEnhancerError {
    pub const fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效或超出支持范围（8000 至 384000 赫兹）",
            Self::InvalidCrossoverFrequency => {
                "低频分频频率无效或超出支持范围（35 至 300 赫兹且须低于奈奎斯特频率）"
            }
            Self::InvalidLowCutFrequency => "低切高通保护频率无效或超出范围（15 至 80 赫兹）",
            Self::InvalidDrive => "激励驱动倍数无效或超出范围（0.25 至 12.0）",
            Self::InvalidCeilingDb => "软限幅上限无效或超出范围（-12.0 至 0.0 分贝）",
            Self::InvalidDryMix => "干声比例无效或超出范围（0.0 至 1.0）",
            Self::InvalidWetMix => "湿声比例无效或超出范围（0.0 至 1.0）",
            Self::InvalidHarmonicMix => "谐波平衡比例无效或超出范围（0.0 至 1.0）",
            Self::InvalidSubOctaveLevel => "次八度分频电平无效或超出范围（0.0 至 1.0）",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        }
    }
}

impl fmt::Display for SubBassEnhancerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubBassEnhancerConfig {
    pub sample_rate_hz: f64,
    pub crossover_hz: f64,
    pub low_cut_hz: f64,
    pub enable_low_cut: bool,
    pub drive: f64,
    pub ceiling_db: f64,
    pub dry_mix: f32,
    pub wet_mix: f32,
    pub harmonic_mix: f32,
    pub sub_octave_level: f32,
    pub mode: SubHarmonicMode,
}

impl Default for SubBassEnhancerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            crossover_hz: DEFAULT_CROSSOVER_HZ,
            low_cut_hz: DEFAULT_LOW_CUT_HZ,
            enable_low_cut: true,
            drive: DEFAULT_DRIVE,
            ceiling_db: DEFAULT_CEILING_DB,
            dry_mix: DEFAULT_DRY_MIX,
            wet_mix: DEFAULT_WET_MIX,
            harmonic_mix: DEFAULT_HARMONIC_MIX,
            sub_octave_level: DEFAULT_SUB_OCTAVE_LEVEL,
            mode: SubHarmonicMode::HybridBlend,
        }
    }
}

impl SubBassEnhancerConfig {
    pub fn validate(&self) -> Result<(), SubBassEnhancerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SubBassEnhancerError::InvalidSampleRate);
        }
        let max_safe_hz = self.sample_rate_hz * NYQUIST_RATIO;
        if !self.crossover_hz.is_finite()
            || self.crossover_hz < MIN_CROSSOVER_HZ
            || self.crossover_hz > MAX_CROSSOVER_HZ
            || self.crossover_hz >= max_safe_hz
        {
            return Err(SubBassEnhancerError::InvalidCrossoverFrequency);
        }
        if !self.low_cut_hz.is_finite()
            || self.low_cut_hz < MIN_LOW_CUT_HZ
            || self.low_cut_hz > MAX_LOW_CUT_HZ
            || self.low_cut_hz >= max_safe_hz
            || self.low_cut_hz >= self.crossover_hz
        {
            return Err(SubBassEnhancerError::InvalidLowCutFrequency);
        }
        if !self.drive.is_finite() || self.drive < MIN_DRIVE || self.drive > MAX_DRIVE {
            return Err(SubBassEnhancerError::InvalidDrive);
        }
        if !self.ceiling_db.is_finite()
            || self.ceiling_db < MIN_CEILING_DB
            || self.ceiling_db > MAX_CEILING_DB
        {
            return Err(SubBassEnhancerError::InvalidCeilingDb);
        }
        if !self.dry_mix.is_finite() || self.dry_mix < 0.0 || self.dry_mix > 1.0 {
            return Err(SubBassEnhancerError::InvalidDryMix);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(SubBassEnhancerError::InvalidWetMix);
        }
        if !self.harmonic_mix.is_finite() || self.harmonic_mix < 0.0 || self.harmonic_mix > 1.0 {
            return Err(SubBassEnhancerError::InvalidHarmonicMix);
        }
        if !self.sub_octave_level.is_finite()
            || self.sub_octave_level < 0.0
            || self.sub_octave_level > 1.0
        {
            return Err(SubBassEnhancerError::InvalidSubOctaveLevel);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SubBassEnhancerStats {
    pub peak_input: f32,
    pub peak_sub_band: f32,
    pub peak_output: f32,
    pub max_limiter_reduction_db: f32,
    pub sanitized_samples: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn lowpass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let clamped_hz = clamp_f64(cutoff_hz, 10.0, sample_rate_hz * NYQUIST_RATIO);
        let k = tan_f64(PI * clamped_hz / sample_rate_hz);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + k / q + k2);
        Self {
            b0: k2 * norm,
            b1: 2.0 * k2 * norm,
            b2: k2 * norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - k / q + k2) * norm,
        }
    }

    fn highpass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let clamped_hz = clamp_f64(cutoff_hz, 10.0, sample_rate_hz * NYQUIST_RATIO);
        let k = tan_f64(PI * clamped_hz / sample_rate_hz);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + k / q + k2);
        Self {
            b0: norm,
            b1: -2.0 * norm,
            b2: norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - k / q + k2) * norm,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    const fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, coeffs: BiquadCoeffs, input: f64) -> f64 {
        let safe_in = flush_denormal_f64(input);
        let output = flush_denormal_f64(coeffs.b0 * safe_in + self.z1);
        self.z1 = flush_denormal_f64(coeffs.b1 * safe_in - coeffs.a1 * output + self.z2);
        self.z2 = flush_denormal_f64(coeffs.b2 * safe_in - coeffs.a2 * output);
        output
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct LinkwitzRiley4State {
    lp_stage1: BiquadState,
    lp_stage2: BiquadState,
    hp_stage1: BiquadState,
    hp_stage2: BiquadState,
}

impl LinkwitzRiley4State {
    const fn zero() -> Self {
        Self {
            lp_stage1: BiquadState::zero(),
            lp_stage2: BiquadState::zero(),
            hp_stage1: BiquadState::zero(),
            hp_stage2: BiquadState::zero(),
        }
    }

    fn reset(&mut self) {
        self.lp_stage1.reset();
        self.lp_stage2.reset();
        self.hp_stage1.reset();
        self.hp_stage2.reset();
    }

    fn split(
        &mut self,
        lp_coeffs: BiquadCoeffs,
        hp_coeffs: BiquadCoeffs,
        input: f64,
    ) -> (f64, f64) {
        let low1 = self.lp_stage1.process(lp_coeffs, input);
        let low = self.lp_stage2.process(lp_coeffs, low1);
        let high1 = self.hp_stage1.process(hp_coeffs, input);
        let high = self.hp_stage2.process(hp_coeffs, high1);
        (low, high)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct DcBlocker {
    prev_in: f64,
    prev_out: f64,
}

impl DcBlocker {
    const fn zero() -> Self {
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let safe_in = flush_denormal_f64(input);
        let output = flush_denormal_f64(safe_in - self.prev_in + DC_BLOCKER_POLE * self.prev_out);
        self.prev_in = safe_in;
        self.prev_out = output;
        output
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SubOctaveState {
    prev_sample: f64,
    flip_sign: f64,
    envelope: f64,
    smooth_lp: BiquadState,
}

impl SubOctaveState {
    const fn zero() -> Self {
        Self {
            prev_sample: 0.0,
            flip_sign: 1.0,
            envelope: 0.0,
            smooth_lp: BiquadState::zero(),
        }
    }

    fn reset(&mut self) {
        self.prev_sample = 0.0;
        self.flip_sign = 1.0;
        self.envelope = 0.0;
        self.smooth_lp.reset();
    }

    fn process(
        &mut self,
        input: f64,
        attack_coeff: f64,
        release_coeff: f64,
        lp_coeffs: BiquadCoeffs,
    ) -> f64 {
        let safe_in = flush_denormal_f64(input);
        if self.prev_sample <= 0.0 && safe_in > 0.0 {
            self.flip_sign = -self.flip_sign;
        }
        self.prev_sample = safe_in;
        let magnitude = abs_f64(safe_in);
        let coeff = if magnitude > self.envelope {
            attack_coeff
        } else {
            release_coeff
        };
        self.envelope = flush_denormal_f64(coeff * self.envelope + (1.0 - coeff) * magnitude);
        let square_wave = self.flip_sign * self.envelope;
        self.smooth_lp.process(lp_coeffs, square_wave)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ChannelCore {
    crossover: LinkwitzRiley4State,
    dc_blocker_half: DcBlocker,
    dc_blocker_full: DcBlocker,
    sub_octave: SubOctaveState,
    harmonic_lp: BiquadState,
    low_cut_stage: BiquadState,
}

impl ChannelCore {
    const fn zero() -> Self {
        Self {
            crossover: LinkwitzRiley4State::zero(),
            dc_blocker_half: DcBlocker::zero(),
            dc_blocker_full: DcBlocker::zero(),
            sub_octave: SubOctaveState::zero(),
            harmonic_lp: BiquadState::zero(),
            low_cut_stage: BiquadState::zero(),
        }
    }

    fn reset(&mut self) {
        self.crossover.reset();
        self.dc_blocker_half.reset();
        self.dc_blocker_full.reset();
        self.sub_octave.reset();
        self.harmonic_lp.reset();
        self.low_cut_stage.reset();
    }

    fn synthesize_channel(
        &mut self,
        coeffs: &DspCoefficients,
        input: f64,
        config: &SubBassEnhancerConfig,
    ) -> (f64, f64, f64) {
        let (low_band, _high_band) = self
            .crossover
            .split(coeffs.xover_lp, coeffs.xover_hp, input);
        let driven = low_band * config.drive;

        let half_rect = if driven > 0.0 { driven } else { 0.0 };
        let half_harmonic = self.dc_blocker_half.process(half_rect) * 2.0;

        let full_rect = abs_f64(driven);
        let full_harmonic = self.dc_blocker_full.process(full_rect);

        let sub_oct = self.sub_octave.process(
            low_band,
            coeffs.env_attack,
            coeffs.env_release,
            coeffs.sub_smooth_lp,
        );

        let harmonic_mix = config.harmonic_mix as f64;
        let sub_level = config.sub_octave_level as f64;

        let raw_synth = match config.mode {
            SubHarmonicMode::HalfWaveDoubler => half_harmonic,
            SubHarmonicMode::FullWaveDoubler => full_harmonic,
            SubHarmonicMode::SubOctaveDivider => sub_oct * 1.4,
            SubHarmonicMode::HybridBlend => {
                let even_blend =
                    half_harmonic * (1.0 - harmonic_mix) + full_harmonic * harmonic_mix;
                let soft_odd = tanh_f64(driven * 1.25);
                even_blend * 0.6 + soft_odd * 0.4 + sub_oct * sub_level
            }
        };

        let smoothed_synth = self.harmonic_lp.process(coeffs.harmonic_lp, raw_synth);
        let shaped_wet = if config.enable_low_cut {
            self.low_cut_stage
                .process(coeffs.low_cut_hp, smoothed_synth)
        } else {
            smoothed_synth
        };

        let dry = input * (config.dry_mix as f64);
        let wet = shaped_wet * (config.wet_mix as f64);
        let summed = dry + wet;
        (summed, abs_f64(low_band), abs_f64(shaped_wet))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct DspCoefficients {
    xover_lp: BiquadCoeffs,
    xover_hp: BiquadCoeffs,
    harmonic_lp: BiquadCoeffs,
    sub_smooth_lp: BiquadCoeffs,
    low_cut_hp: BiquadCoeffs,
    env_attack: f64,
    env_release: f64,
    ceiling_lin: f64,
}

impl DspCoefficients {
    fn from_config(config: &SubBassEnhancerConfig) -> Self {
        let sr = config.sample_rate_hz;
        let xover = config.crossover_hz;
        let harmonic_cutoff = clamp_f64(xover * 2.5, xover + 20.0, sr * NYQUIST_RATIO);
        let sub_cutoff = clamp_f64(xover * 0.85, 25.0, sr * NYQUIST_RATIO);
        let env_attack = exp_f64(-1000.0 / (ENVELOPE_ATTACK_MS * sr));
        let env_release = exp_f64(-1000.0 / (ENVELOPE_RELEASE_MS * sr));
        let ceiling_lin = clamp_f64(db_to_linear_f64(config.ceiling_db), 0.1, 1.0);
        Self {
            xover_lp: BiquadCoeffs::lowpass(sr, xover, BUTTERWORTH_Q),
            xover_hp: BiquadCoeffs::highpass(sr, xover, BUTTERWORTH_Q),
            harmonic_lp: BiquadCoeffs::lowpass(sr, harmonic_cutoff, BUTTERWORTH_Q),
            sub_smooth_lp: BiquadCoeffs::lowpass(sr, sub_cutoff, BUTTERWORTH_Q),
            low_cut_hp: BiquadCoeffs::highpass(sr, config.low_cut_hz, BUTTERWORTH_Q),
            env_attack,
            env_release,
            ceiling_lin,
        }
    }
}

#[inline]
fn soft_limit_value(sample: f64, ceiling: f64) -> (f64, f64) {
    let safe = flush_denormal_f64(sample);
    let safe_ceiling = if ceiling < EPSILON_F64 {
        EPSILON_F64
    } else {
        ceiling
    };
    let normalized = safe / safe_ceiling;
    let mag = abs_f64(normalized);
    if mag <= SOFT_CLIP_KNEE_START {
        return (safe, 0.0);
    }
    let knee_span = 1.0 - SOFT_CLIP_KNEE_START;
    let excess = mag - SOFT_CLIP_KNEE_START;
    let shaped_mag = SOFT_CLIP_KNEE_START + knee_span * tanh_f64(excess / knee_span);
    let limited_mag = if shaped_mag > 1.0 { 1.0 } else { shaped_mag };
    let sign = if normalized < 0.0 { -1.0 } else { 1.0 };
    let limited = sign * limited_mag * safe_ceiling;
    let reduction_ratio = if mag > EPSILON_F64 {
        limited_mag / mag
    } else {
        1.0
    };
    let reduction_db = -linear_to_db_f64(reduction_ratio);
    let clamped_db = if reduction_db < 0.0 {
        0.0
    } else {
        reduction_db
    };
    (flush_denormal_f64(limited), clamped_db)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubBassEnhancer {
    config: SubBassEnhancerConfig,
    coeffs: DspCoefficients,
    core_state: ChannelCore,
    stats: SubBassEnhancerStats,
}

impl SubBassEnhancer {
    pub fn new(config: SubBassEnhancerConfig) -> Result<Self, SubBassEnhancerError> {
        config.validate()?;
        let coeffs = DspCoefficients::from_config(&config);
        Ok(Self {
            config,
            coeffs,
            core_state: ChannelCore::zero(),
            stats: SubBassEnhancerStats::default(),
        })
    }

    pub fn set_config(
        &mut self,
        config: SubBassEnhancerConfig,
    ) -> Result<(), SubBassEnhancerError> {
        config.validate()?;
        self.coeffs = DspCoefficients::from_config(&config);
        self.config = config;
        Ok(())
    }

    pub const fn config(&self) -> &SubBassEnhancerConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.core_state.reset();
    }

    pub fn stats(&self) -> SubBassEnhancerStats {
        self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats = SubBassEnhancerStats::default();
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let (clean_in, was_bad) = sanitize_f32(input);
        if was_bad {
            self.stats.sanitized_samples = self.stats.sanitized_samples.saturating_add(1);
        }
        let in_f64 = clean_in as f64;
        let in_peak = abs_f32(clean_in);
        if in_peak > self.stats.peak_input {
            self.stats.peak_input = in_peak;
        }

        let (summed, sub_peak, _wet_peak) =
            self.core_state
                .synthesize_channel(&self.coeffs, in_f64, &self.config);
        let sub_peak_f32 = sub_peak as f32;
        if sub_peak_f32 > self.stats.peak_sub_band {
            self.stats.peak_sub_band = sub_peak_f32;
        }

        let (limited, gr_db) = soft_limit_value(summed, self.coeffs.ceiling_lin);
        let gr_f32 = gr_db as f32;
        if gr_f32 > self.stats.max_limiter_reduction_db {
            self.stats.max_limiter_reduction_db = gr_f32;
        }

        let (clean_out, out_bad) = sanitize_f64(limited);
        if out_bad {
            self.stats.sanitized_samples = self.stats.sanitized_samples.saturating_add(1);
        }
        let out_f32 = clean_out as f32;
        let out_peak = abs_f32(out_f32);
        if out_peak > self.stats.peak_output {
            self.stats.peak_output = out_peak;
        }
        out_f32
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), SubBassEnhancerError> {
        if input.len() != output.len() {
            return Err(SubBassEnhancerError::BufferLengthMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoSubBassEnhancer {
    config: SubBassEnhancerConfig,
    coeffs: DspCoefficients,
    left_state: ChannelCore,
    right_state: ChannelCore,
    stats: SubBassEnhancerStats,
}

impl StereoSubBassEnhancer {
    pub fn new(config: SubBassEnhancerConfig) -> Result<Self, SubBassEnhancerError> {
        config.validate()?;
        let coeffs = DspCoefficients::from_config(&config);
        Ok(Self {
            config,
            coeffs,
            left_state: ChannelCore::zero(),
            right_state: ChannelCore::zero(),
            stats: SubBassEnhancerStats::default(),
        })
    }

    pub fn set_config(
        &mut self,
        config: SubBassEnhancerConfig,
    ) -> Result<(), SubBassEnhancerError> {
        config.validate()?;
        self.coeffs = DspCoefficients::from_config(&config);
        self.config = config;
        Ok(())
    }

    pub const fn config(&self) -> &SubBassEnhancerConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.left_state.reset();
        self.right_state.reset();
    }

    pub fn stats(&self) -> SubBassEnhancerStats {
        self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats = SubBassEnhancerStats::default();
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (clean_l, bad_l) = sanitize_f32(left);
        let (clean_r, bad_r) = sanitize_f32(right);
        if bad_l {
            self.stats.sanitized_samples = self.stats.sanitized_samples.saturating_add(1);
        }
        if bad_r {
            self.stats.sanitized_samples = self.stats.sanitized_samples.saturating_add(1);
        }
        let in_peak = {
            let pl = abs_f32(clean_l);
            let pr = abs_f32(clean_r);
            if pl > pr { pl } else { pr }
        };
        if in_peak > self.stats.peak_input {
            self.stats.peak_input = in_peak;
        }

        let (sum_l, sub_l, _wet_l) =
            self.left_state
                .synthesize_channel(&self.coeffs, clean_l as f64, &self.config);
        let (sum_r, sub_r, _wet_r) =
            self.right_state
                .synthesize_channel(&self.coeffs, clean_r as f64, &self.config);

        let sub_peak = {
            let sl = sub_l as f32;
            let sr = sub_r as f32;
            if sl > sr { sl } else { sr }
        };
        if sub_peak > self.stats.peak_sub_band {
            self.stats.peak_sub_band = sub_peak;
        }

        let linked_peak = {
            let al = abs_f64(sum_l);
            let ar = abs_f64(sum_r);
            if al > ar { al } else { ar }
        };
        let (limited_peak, gr_db) = soft_limit_value(linked_peak, self.coeffs.ceiling_lin);
        let link_gain = if linked_peak > EPSILON_F64 {
            limited_peak / linked_peak
        } else {
            1.0
        };
        let gr_f32 = gr_db as f32;
        if gr_f32 > self.stats.max_limiter_reduction_db {
            self.stats.max_limiter_reduction_db = gr_f32;
        }

        let (out_l_f64, out_bad_l) = sanitize_f64(sum_l * link_gain);
        let (out_r_f64, out_bad_r) = sanitize_f64(sum_r * link_gain);
        if out_bad_l {
            self.stats.sanitized_samples = self.stats.sanitized_samples.saturating_add(1);
        }
        if out_bad_r {
            self.stats.sanitized_samples = self.stats.sanitized_samples.saturating_add(1);
        }
        let out_l = out_l_f64 as f32;
        let out_r = out_r_f64 as f32;
        let out_peak = {
            let al = abs_f32(out_l);
            let ar = abs_f32(out_r);
            if al > ar { al } else { ar }
        };
        if out_peak > self.stats.peak_output {
            self.stats.peak_output = out_peak;
        }
        (out_l, out_r)
    }

    pub fn process_stereo_blocks(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), SubBassEnhancerError> {
        if left.len() != right.len() {
            return Err(SubBassEnhancerError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (nl, nr) = self.process_frame(*l, *r);
            *l = nl;
            *r = nr;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
