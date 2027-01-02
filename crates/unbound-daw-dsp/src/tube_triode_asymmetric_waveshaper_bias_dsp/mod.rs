#![cfg_attr(not(test), no_std)]

use core::f64::consts::{LN_2, TAU};
use core::fmt;

const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const LN_10: f64 = 2.302_585_092_994_046;
const INV_LN_10: f64 = 0.434_294_481_903_251_8;
const SQRT_HALF: f64 = 0.707_106_781_186_547_6;
const SQRT_TWO: f64 = 1.414_213_562_373_095_1;
const HALF_PI: f64 = 1.570_796_326_794_896_6;
const MIN_LINEAR_FOR_DB: f64 = 1.0e-12;
const FLOOR_DB: f64 = -120.0;

const HALFBAND_BUF_LEN: usize = 16;
const HALFBAND_BUF_MASK: usize = HALFBAND_BUF_LEN - 1;
const HALFBAND_LATENCY_BASE_SAMPLES: usize = 7;

const HB_C1: f64 = 0.314_227_642_1;
const HB_C3: f64 = -0.092_748_191_5;
const HB_C5: f64 = 0.036_842_714_9;
const HB_C7: f64 = -0.008_322_165_5;

#[inline]
pub fn flush_denormal_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_sample_f32(value: f32) -> f64 {
    flush_denormal_f64(f64::from(value))
}

#[inline]
pub fn clamp_f64(value: f64, lo: f64, hi: f64) -> f64 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

#[inline]
fn check_range(value: f64, lo: f64, hi: f64, err: TubeTriodeError) -> Result<(), TubeTriodeError> {
    if !value.is_finite() || value < lo || value > hi {
        Err(err)
    } else {
        Ok(())
    }
}

pub fn sqrt_f64(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    let exp = ((value.to_bits() >> 52) as i64) - 1023;
    let guess_bits = (((exp >> 1) + 1023) as u64) << 52;
    let mut x = f64::from_bits(guess_bits);
    if x <= 0.0 || !x.is_finite() {
        x = value;
    }
    let mut step = 0usize;
    while step < 7 {
        x = 0.5 * (x + value / x);
        step += 1;
    }
    x
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { 0.0 } else { 1.0e300 };
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return 1.0e300;
    }
    let scaled = x / LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut idx = 1usize;
    while idx <= 14 {
        term *= r / (idx as f64);
        sum += term;
        idx += 1;
    }
    let pow2 = if (-1022..=1023).contains(&k) {
        f64::from_bits(((k + 1023) as u64) << 52)
    } else if k < -1022 {
        0.0
    } else {
        1.0e300
    };
    sum * pow2
}

pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) as i64) - 1023;
    let mut m = f64::from_bits((bits & 0x000F_FFFF_FFFF_FFFF) | (1023u64 << 52));
    if m > SQRT_TWO {
        m *= 0.5;
        exp += 1;
    } else if m < SQRT_HALF {
        m *= 2.0;
        exp -= 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut power = y;
    let mut series = 0.0;
    let mut denom = 1.0;
    let mut step = 0usize;
    while step < 9 {
        series += power / denom;
        power *= y2;
        denom += 2.0;
        step += 1;
    }
    2.0 * series + (exp as f64) * LN_2
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    let mag = linear.abs();
    if !mag.is_finite() || mag <= MIN_LINEAR_FOR_DB {
        return FLOOR_DB;
    }
    20.0 * ln_f64(mag) * INV_LN_10
}

pub fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { -1.0 } else { 1.0 };
    }
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2 = exp_f64(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

pub fn sin_cos_f64(angle_rad: f64) -> (f64, f64) {
    if !angle_rad.is_finite() {
        return (0.0, 1.0);
    }
    let q_float = angle_rad / HALF_PI;
    let q = if q_float >= 0.0 {
        (q_float + 0.5) as i64
    } else {
        (q_float - 0.5) as i64
    };
    let r = angle_rad - (q as f64) * HALF_PI;
    let r2 = r * r;
    let s = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0 + r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))));
    let c = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0 + r2 * (-1.0 / 720.0 + r2 * (1.0 / 40_320.0 - r2 / 3_628_800.0))));
    match q.rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TubeTriodeError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidAsymmetry,
    InvalidEvenHarmonicMix,
    InvalidOddHarmonicMix,
    InvalidBiasResting,
    InvalidSagDepth,
    InvalidSagTimeMs,
    InvalidDcBlockerHz,
    InvalidWetMix,
    InvalidOutputTrimDb,
    InvalidWarmthTilt,
    InvalidStereoLink,
    BufferLengthMismatch,
    ChannelBufferLengthMismatch,
}

impl TubeTriodeError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出允许范围，需介于每秒八千至三十八万四千赫兹之间",
            Self::InvalidDriveDb => "激励增益超出允许范围，需介于零分贝至三十六分贝之间",
            Self::InvalidAsymmetry => "非对称削波系数超出允许范围，需介于负一至正一之间",
            Self::InvalidEvenHarmonicMix => "偶次谐波塑形比例超出允许范围，需介于零至一之间",
            Self::InvalidOddHarmonicMix => "奇次谐波塑形比例超出允许范围，需介于零至一之间",
            Self::InvalidBiasResting => "静态阴极偏置点超出允许范围，需介于负零点六至正零点六之间",
            Self::InvalidSagDepth => "动态偏置漂移深度超出允许范围，需介于零至一之间",
            Self::InvalidSagTimeMs => {
                "偏置漂移时间常数超出允许范围，需介于零点五毫秒至两千毫秒之间"
            }
            Self::InvalidDcBlockerHz => {
                "直流阻断高通截止频率超出允许范围，需介于二赫兹至一百二十赫兹之间"
            }
            Self::InvalidWetMix => "等响度干湿混合比例超出允许范围，需介于零至一之间",
            Self::InvalidOutputTrimDb => {
                "输出微调增益超出允许范围，需介于负二十四分贝至正二十四分贝之间"
            }
            Self::InvalidWarmthTilt => "电子管音色温暖度倾斜超出允许范围，需介于负一至正一之间",
            Self::InvalidStereoLink => "立体声偏置联动系数超出允许范围，需介于零至一之间",
            Self::BufferLengthMismatch => "输入音频缓冲区与输出音频缓冲区长度不一致",
            Self::ChannelBufferLengthMismatch => "左右声道音频缓冲区长度不一致",
        }
    }
}

impl fmt::Display for TubeTriodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TubeTriodeModel {
    Triode12Ax7,
    Triode12Au7,
    Triode6Sn7,
    Triode300B,
    TriodeEf86TriodeMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriodeModelProfile {
    pub positive_knee: f64,
    pub negative_knee: f64,
    pub grid_conduction_slope: f64,
    pub intrinsic_even_weight: f64,
    pub intrinsic_odd_weight: f64,
    pub cathode_sag_sensitivity: f64,
    pub plate_sag_strength: f64,
    pub resting_bias_offset: f64,
    pub miller_base_hz: f64,
}

impl TubeTriodeModel {
    pub fn profile(&self) -> TriodeModelProfile {
        let (pk, nk, gc, ev, od, cs, ps, rb, mh) = match self {
            Self::Triode12Ax7 => (0.92, 1.18, 1.25, 0.58, 0.72, 0.36, 0.16, 0.08, 15_500.0),
            Self::Triode12Au7 => (1.15, 1.24, 0.95, 0.42, 0.48, 0.24, 0.10, 0.04, 18_500.0),
            Self::Triode6Sn7 => (1.04, 1.22, 1.08, 0.52, 0.56, 0.30, 0.14, 0.06, 16_800.0),
            Self::Triode300B => (0.86, 1.32, 1.34, 0.78, 0.44, 0.42, 0.20, 0.11, 14_200.0),
            Self::TriodeEf86TriodeMode => {
                (0.96, 1.14, 1.18, 0.62, 0.68, 0.34, 0.18, 0.07, 17_200.0)
            }
        };
        TriodeModelProfile {
            positive_knee: pk,
            negative_knee: nk,
            grid_conduction_slope: gc,
            intrinsic_even_weight: ev,
            intrinsic_odd_weight: od,
            cathode_sag_sensitivity: cs,
            plate_sag_strength: ps,
            resting_bias_offset: rb,
            miller_base_hz: mh,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TubeTriodeConfig {
    pub sample_rate_hz: f64,
    pub model: TubeTriodeModel,
    pub drive_db: f64,
    pub asymmetry: f64,
    pub even_harmonic_mix: f64,
    pub odd_harmonic_mix: f64,
    pub bias_resting: f64,
    pub sag_depth: f64,
    pub sag_attack_ms: f64,
    pub sag_release_ms: f64,
    pub dc_blocker_hz: f64,
    pub wet_mix: f64,
    pub output_trim_db: f64,
    pub warmth_tilt: f64,
    pub auto_gain_comp: bool,
    pub oversampling_enabled: bool,
}

impl TubeTriodeConfig {
    pub fn default_for_sample_rate(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            model: TubeTriodeModel::Triode12Ax7,
            drive_db: 10.0,
            asymmetry: 0.25,
            even_harmonic_mix: 0.55,
            odd_harmonic_mix: 0.45,
            bias_resting: 0.05,
            sag_depth: 0.40,
            sag_attack_ms: 8.0,
            sag_release_ms: 140.0,
            dc_blocker_hz: 18.0,
            wet_mix: 1.0,
            output_trim_db: 0.0,
            warmth_tilt: 0.15,
            auto_gain_comp: true,
            oversampling_enabled: true,
        }
    }

    pub fn preset_for_model(sample_rate_hz: f64, model: TubeTriodeModel) -> Self {
        let mut cfg = Self::default_for_sample_rate(sample_rate_hz);
        cfg.model = model;
        let (drive, asym, even, odd, sag) = match model {
            TubeTriodeModel::Triode12Ax7 => (14.0, 0.28, 0.58, 0.62, 0.45),
            TubeTriodeModel::Triode12Au7 => (6.0, 0.12, 0.38, 0.32, 0.25),
            TubeTriodeModel::Triode6Sn7 => (9.0, 0.20, 0.50, 0.46, 0.35),
            TubeTriodeModel::Triode300B => (12.0, 0.45, 0.82, 0.35, 0.55),
            TubeTriodeModel::TriodeEf86TriodeMode => (16.0, 0.32, 0.64, 0.66, 0.48),
        };
        cfg.drive_db = drive;
        cfg.asymmetry = asym;
        cfg.even_harmonic_mix = even;
        cfg.odd_harmonic_mix = odd;
        cfg.sag_depth = sag;
        cfg
    }

    pub fn validate(&self) -> Result<(), TubeTriodeError> {
        use TubeTriodeError as E;
        let chk = |v, lo, hi, e| check_range(v, lo, hi, e);
        chk(
            self.sample_rate_hz,
            8_000.0,
            384_000.0,
            E::InvalidSampleRate,
        )?;
        chk(self.drive_db, 0.0, 36.0, E::InvalidDriveDb)?;
        chk(self.asymmetry, -1.0, 1.0, E::InvalidAsymmetry)?;
        chk(self.even_harmonic_mix, 0.0, 1.0, E::InvalidEvenHarmonicMix)?;
        chk(self.odd_harmonic_mix, 0.0, 1.0, E::InvalidOddHarmonicMix)?;
        chk(self.bias_resting, -0.6, 0.6, E::InvalidBiasResting)?;
        chk(self.sag_depth, 0.0, 1.0, E::InvalidSagDepth)?;
        chk(self.sag_attack_ms, 0.5, 2_000.0, E::InvalidSagTimeMs)?;
        chk(self.sag_release_ms, 0.5, 2_000.0, E::InvalidSagTimeMs)?;
        chk(self.dc_blocker_hz, 2.0, 120.0, E::InvalidDcBlockerHz)?;
        chk(self.wet_mix, 0.0, 1.0, E::InvalidWetMix)?;
        chk(self.output_trim_db, -24.0, 24.0, E::InvalidOutputTrimDb)?;
        chk(self.warmth_tilt, -1.0, 1.0, E::InvalidWarmthTilt)
    }
}

#[inline]
fn eval_halfband_ring(ring: &[f64; HALFBAND_BUF_LEN], write_idx: usize) -> f64 {
    let center = ring[(write_idx + HALFBAND_BUF_LEN - 7) & HALFBAND_BUF_MASK];
    let p1 = ring[(write_idx + HALFBAND_BUF_LEN - 6) & HALFBAND_BUF_MASK]
        + ring[(write_idx + HALFBAND_BUF_LEN - 8) & HALFBAND_BUF_MASK];
    let p3 = ring[(write_idx + HALFBAND_BUF_LEN - 4) & HALFBAND_BUF_MASK]
        + ring[(write_idx + HALFBAND_BUF_LEN - 10) & HALFBAND_BUF_MASK];
    let p5 = ring[(write_idx + HALFBAND_BUF_LEN - 2) & HALFBAND_BUF_MASK]
        + ring[(write_idx + HALFBAND_BUF_LEN - 12) & HALFBAND_BUF_MASK];
    let p7 = ring[write_idx] + ring[(write_idx + HALFBAND_BUF_LEN - 14) & HALFBAND_BUF_MASK];
    0.5 * center + HB_C1 * p1 + HB_C3 * p3 + HB_C5 * p5 + HB_C7 * p7
}

#[derive(Debug, Clone, Copy)]
pub struct HalfbandOversampler2x {
    up_ring: [f64; HALFBAND_BUF_LEN],
    up_write: usize,
    down_ring: [f64; HALFBAND_BUF_LEN],
    down_write: usize,
}

impl HalfbandOversampler2x {
    pub fn new() -> Self {
        Self {
            up_ring: [0.0; HALFBAND_BUF_LEN],
            up_write: 0,
            down_ring: [0.0; HALFBAND_BUF_LEN],
            down_write: 0,
        }
    }

    pub fn reset(&mut self) {
        self.up_ring = [0.0; HALFBAND_BUF_LEN];
        self.up_write = 0;
        self.down_ring = [0.0; HALFBAND_BUF_LEN];
        self.down_write = 0;
    }

    pub fn latency_samples(&self) -> usize {
        HALFBAND_LATENCY_BASE_SAMPLES
    }

    #[inline]
    fn push_up(&mut self, sample: f64) -> f64 {
        self.up_ring[self.up_write] = sample;
        let out = flush_denormal_f64(2.0 * eval_halfband_ring(&self.up_ring, self.up_write));
        self.up_write = (self.up_write + 1) & HALFBAND_BUF_MASK;
        out
    }

    #[inline]
    pub fn upsample_pair(&mut self, input: f64) -> [f64; 2] {
        [self.push_up(input), self.push_up(0.0)]
    }

    #[inline]
    pub fn downsample_pair(&mut self, pair: [f64; 2]) -> f64 {
        self.down_ring[self.down_write] = pair[0];
        self.down_write = (self.down_write + 1) & HALFBAND_BUF_MASK;
        self.down_ring[self.down_write] = pair[1];
        let out = flush_denormal_f64(eval_halfband_ring(&self.down_ring, self.down_write));
        self.down_write = (self.down_write + 1) & HALFBAND_BUF_MASK;
        out
    }
}

impl Default for HalfbandOversampler2x {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy)]
struct DryAlignmentDelay {
    ring: [f64; HALFBAND_BUF_LEN],
    write_idx: usize,
    delay_samples: usize,
}

impl DryAlignmentDelay {
    fn new(delay_samples: usize) -> Self {
        Self {
            ring: [0.0; HALFBAND_BUF_LEN],
            write_idx: 0,
            delay_samples: delay_samples.min(HALFBAND_BUF_LEN - 1),
        }
    }

    fn set_delay(&mut self, delay_samples: usize) {
        self.delay_samples = delay_samples.min(HALFBAND_BUF_LEN - 1);
    }

    fn reset(&mut self) {
        self.ring = [0.0; HALFBAND_BUF_LEN];
        self.write_idx = 0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        self.ring[self.write_idx] = input;
        let out = if self.delay_samples == 0 {
            input
        } else {
            let read_idx =
                (self.write_idx + HALFBAND_BUF_LEN - self.delay_samples) & HALFBAND_BUF_MASK;
            self.ring[read_idx]
        };
        self.write_idx = (self.write_idx + 1) & HALFBAND_BUF_MASK;
        out
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CathodeBiasSagTracker {
    attack_coeff: f64,
    release_coeff: f64,
    envelope: f64,
    bias_resting: f64,
    sag_depth: f64,
    sag_sensitivity: f64,
    plate_sag_strength: f64,
    current_bias: f64,
    current_sag_amount: f64,
    plate_sag_gain: f64,
}

impl CathodeBiasSagTracker {
    pub fn new(
        sample_rate_hz: f64,
        bias_resting: f64,
        sag_depth: f64,
        sag_attack_ms: f64,
        sag_release_ms: f64,
        profile: TriodeModelProfile,
    ) -> Self {
        let mut tracker = Self::default();
        tracker.configure(
            sample_rate_hz,
            bias_resting,
            sag_depth,
            sag_attack_ms,
            sag_release_ms,
            profile,
        );
        tracker
    }

    pub fn configure(
        &mut self,
        sample_rate_hz: f64,
        bias_resting: f64,
        sag_depth: f64,
        sag_attack_ms: f64,
        sag_release_ms: f64,
        profile: TriodeModelProfile,
    ) {
        let atk_s = (sag_attack_ms * 0.001).max(1.0e-5);
        let rel_s = (sag_release_ms * 0.001).max(1.0e-5);
        self.attack_coeff = exp_f64(-1.0 / (atk_s * sample_rate_hz));
        self.release_coeff = exp_f64(-1.0 / (rel_s * sample_rate_hz));
        self.bias_resting = clamp_f64(bias_resting + profile.resting_bias_offset, -0.75, 0.75);
        self.sag_depth = clamp_f64(sag_depth, 0.0, 1.0);
        self.sag_sensitivity = profile.cathode_sag_sensitivity;
        self.plate_sag_strength = profile.plate_sag_strength;
        self.refresh_derived_state();
    }

    pub fn reset(&mut self) {
        self.envelope = 0.0;
        self.refresh_derived_state();
    }

    #[inline]
    fn refresh_derived_state(&mut self) {
        let compressed_env = self.envelope / (1.0 + 0.65 * self.envelope);
        let sag_shift = clamp_f64(
            compressed_env * self.sag_depth * self.sag_sensitivity * 1.4,
            0.0,
            0.65,
        );
        self.current_sag_amount = sag_shift;
        self.current_bias = clamp_f64(self.bias_resting - sag_shift, -0.88, 0.88);
        let plate_drop = clamp_f64(
            compressed_env * self.sag_depth * self.plate_sag_strength,
            0.0,
            0.45,
        );
        self.plate_sag_gain = 1.0 - plate_drop;
    }

    #[inline]
    pub fn update(&mut self, detector_signal: f64) -> (f64, f64) {
        let level = detector_signal.abs();
        let coeff = if level > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope = flush_denormal_f64(coeff * self.envelope + (1.0 - coeff) * level);
        self.refresh_derived_state();
        (self.current_bias, self.plate_sag_gain)
    }

    #[inline]
    pub fn current_bias(&self) -> f64 {
        self.current_bias
    }

    #[inline]
    pub fn current_sag_amount(&self) -> f64 {
        self.current_sag_amount
    }

    #[inline]
    pub fn plate_sag_gain(&self) -> f64 {
        self.plate_sag_gain
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DcBlockerFilter {
    pole_r: f64,
    prev_x: f64,
    prev_y: f64,
    dc_estimate: f64,
    dc_smooth_coeff: f64,
}

impl DcBlockerFilter {
    pub fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let mut filter = Self::default();
        filter.configure(sample_rate_hz, cutoff_hz);
        filter
    }

    pub fn configure(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let clamped_fc = clamp_f64(cutoff_hz, 2.0, sample_rate_hz * 0.15);
        self.pole_r = clamp_f64(exp_f64(-TAU * clamped_fc / sample_rate_hz), 0.70, 0.999_95);
        self.dc_smooth_coeff = clamp_f64(exp_f64(-1.0 / (0.05 * sample_rate_hz)), 0.90, 0.9999);
    }

    pub fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
        self.dc_estimate = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let y = flush_denormal_f64(input - self.prev_x + self.pole_r * self.prev_y);
        self.prev_x = input;
        self.prev_y = y;
        let residual_dc = input - y;
        self.dc_estimate = flush_denormal_f64(
            self.dc_smooth_coeff * self.dc_estimate + (1.0 - self.dc_smooth_coeff) * residual_dc,
        );
        y
    }

    #[inline]
    pub fn estimated_dc_offset(&self) -> f64 {
        self.dc_estimate
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct MillerWarmthFilter {
    lowpass_coeff: f64,
    tilt_amount: f64,
    lowpass_state: f64,
}

impl MillerWarmthFilter {
    fn configure(&mut self, sample_rate_hz: f64, base_hz: f64, tilt_amount: f64) {
        let clamped_tilt = clamp_f64(tilt_amount, -1.0, 1.0);
        let cutoff_hz = clamp_f64(
            base_hz * (1.0 - 0.52 * clamped_tilt),
            2_200.0,
            sample_rate_hz * 0.42,
        );
        self.lowpass_coeff = clamp_f64(exp_f64(-TAU * cutoff_hz / sample_rate_hz), 0.0, 0.995);
        self.tilt_amount = clamped_tilt;
    }

    fn reset(&mut self) {
        self.lowpass_state = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        self.lowpass_state = flush_denormal_f64(
            self.lowpass_coeff * self.lowpass_state + (1.0 - self.lowpass_coeff) * input,
        );
        let high_component = input - self.lowpass_state;
        flush_denormal_f64(self.lowpass_state + (1.0 - 0.48 * self.tilt_amount) * high_component)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TriodeAsymmetricWaveshaper {
    profile: TriodeModelProfile,
    asymmetry: f64,
    even_mix: f64,
    odd_mix: f64,
}

impl TriodeAsymmetricWaveshaper {
    pub fn new(profile: TriodeModelProfile, asymmetry: f64, even_mix: f64, odd_mix: f64) -> Self {
        Self {
            profile,
            asymmetry: clamp_f64(asymmetry, -1.0, 1.0),
            even_mix: clamp_f64(even_mix, 0.0, 1.0),
            odd_mix: clamp_f64(odd_mix, 0.0, 1.0),
        }
    }

    pub fn configure(
        &mut self,
        profile: TriodeModelProfile,
        asymmetry: f64,
        even_mix: f64,
        odd_mix: f64,
    ) {
        self.profile = profile;
        self.asymmetry = clamp_f64(asymmetry, -1.0, 1.0);
        self.even_mix = clamp_f64(even_mix, 0.0, 1.0);
        self.odd_mix = clamp_f64(odd_mix, 0.0, 1.0);
    }

    #[inline]
    fn raw_transfer(&self, driven: f64, effective_bias: f64) -> f64 {
        let asym = self.asymmetry;
        let asym_mag = asym.abs();
        let shifted = driven + effective_bias + 0.25 * asym;
        let base_knee = 0.5 * (self.profile.positive_knee + self.profile.negative_knee);
        let pos_knee = clamp_f64(base_knee * (1.0 - 0.34 * asym), 0.35, 2.20);
        let neg_knee = clamp_f64(base_knee * (1.0 + 0.34 * asym), 0.35, 2.40);
        let slope = 1.0 + (self.profile.grid_conduction_slope - 1.0) * asym_mag;

        let core_triode = if shifted >= 0.0 {
            pos_knee * tanh_f64(shifted * slope / pos_knee)
        } else {
            let abs_s = -shifted;
            let cutoff_blend = 0.28 * asym_mag;
            let soft_cutoff = abs_s / (neg_knee + 0.72 * abs_s);
            -neg_knee
                * ((1.0 - cutoff_blend) * tanh_f64(abs_s * slope / neg_knee)
                    + cutoff_blend * soft_cutoff)
        };

        let odd_weight = self.odd_mix * self.profile.intrinsic_odd_weight;
        let odd_branch = tanh_f64(driven * (1.0 + 1.35 * odd_weight));

        let even_weight = self.even_mix * self.profile.intrinsic_even_weight;
        let even_sign = if asym >= 0.0 { -1.0 } else { 1.0 };
        let even_quad = (driven * driven) / (1.0 + 0.75 * driven.abs());
        let even_branch = even_sign * 0.34 * even_weight * even_quad;

        let blend_odd = 0.38 * odd_weight;
        flush_denormal_f64((1.0 - blend_odd) * core_triode + blend_odd * odd_branch + even_branch)
    }

    #[inline]
    pub fn shape(&self, driven: f64, effective_bias: f64, plate_sag_gain: f64) -> f64 {
        let zero_ref = self.raw_transfer(0.0, effective_bias);
        flush_denormal_f64((self.raw_transfer(driven, effective_bias) - zero_ref) * plate_sag_gain)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct EqualLoudnessDryWetMixer {
    dry_gain: f64,
    wet_gain: f64,
    auto_comp_gain: f64,
    output_trim_gain: f64,
}

impl EqualLoudnessDryWetMixer {
    pub fn new(wet_mix: f64, drive_db: f64, output_trim_db: f64, auto_gain_comp: bool) -> Self {
        let mut mixer = Self::default();
        mixer.configure(wet_mix, drive_db, output_trim_db, auto_gain_comp);
        mixer
    }

    pub fn configure(
        &mut self,
        wet_mix: f64,
        drive_db: f64,
        output_trim_db: f64,
        auto_gain_comp: bool,
    ) {
        let m = clamp_f64(wet_mix, 0.0, 1.0);
        if m <= 1.0e-9 {
            self.dry_gain = 1.0;
            self.wet_gain = 0.0;
        } else if m >= 1.0 - 1.0e-9 {
            self.dry_gain = 0.0;
            self.wet_gain = 1.0;
        } else {
            let (sin_v, cos_v) = sin_cos_f64(m * HALF_PI);
            self.dry_gain = cos_v;
            self.wet_gain = sin_v;
        }
        self.auto_comp_gain = if auto_gain_comp {
            let drive_lin = db_to_linear(clamp_f64(drive_db, 0.0, 36.0));
            clamp_f64(
                1.0 / sqrt_f64(1.0 + 0.55 * (drive_lin - 1.0).max(0.0)),
                0.22,
                1.0,
            )
        } else {
            1.0
        };
        self.output_trim_gain = db_to_linear(clamp_f64(output_trim_db, -24.0, 24.0));
    }

    #[inline]
    pub fn mix(&self, dry_aligned: f64, wet_shaped: f64) -> f64 {
        let combined =
            self.dry_gain * dry_aligned + self.wet_gain * (wet_shaped * self.auto_comp_gain);
        flush_denormal_f64(combined * self.output_trim_gain)
    }

    #[inline]
    pub fn dry_gain(&self) -> f64 {
        self.dry_gain
    }
    #[inline]
    pub fn wet_gain(&self) -> f64 {
        self.wet_gain
    }
    #[inline]
    pub fn auto_comp_gain(&self) -> f64 {
        self.auto_comp_gain
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TubeTriodeTelemetry {
    pub input_peak_db: f32,
    pub output_peak_db: f32,
    pub drive_linear: f32,
    pub current_bias: f32,
    pub bias_sag_amount: f32,
    pub plate_sag_db: f32,
    pub estimated_dc_offset: f32,
    pub harmonic_activity: f32,
    pub processed_samples: u64,
}

impl Default for TubeTriodeTelemetry {
    fn default() -> Self {
        Self {
            input_peak_db: FLOOR_DB as f32,
            output_peak_db: FLOOR_DB as f32,
            drive_linear: 1.0,
            current_bias: 0.0,
            bias_sag_amount: 0.0,
            plate_sag_db: 0.0,
            estimated_dc_offset: 0.0,
            harmonic_activity: 0.0,
            processed_samples: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TubeTriodeSaturatorMono {
    config: TubeTriodeConfig,
    drive_linear: f64,
    oversampler: HalfbandOversampler2x,
    dry_delay: DryAlignmentDelay,
    sag_tracker: CathodeBiasSagTracker,
    waveshaper: TriodeAsymmetricWaveshaper,
    warmth_filter: MillerWarmthFilter,
    dc_blocker: DcBlockerFilter,
    mixer: EqualLoudnessDryWetMixer,
    input_peak_env: f64,
    output_peak_env: f64,
    harmonic_activity_env: f64,
    meter_release_coeff: f64,
    processed_samples: u64,
}

impl TubeTriodeSaturatorMono {
    pub fn new(config: TubeTriodeConfig) -> Result<Self, TubeTriodeError> {
        config.validate()?;
        let mut instance = Self {
            config,
            drive_linear: 1.0,
            oversampler: HalfbandOversampler2x::new(),
            dry_delay: DryAlignmentDelay::new(0),
            sag_tracker: CathodeBiasSagTracker::default(),
            waveshaper: TriodeAsymmetricWaveshaper::new(config.model.profile(), 0.0, 0.0, 0.0),
            warmth_filter: MillerWarmthFilter::default(),
            dc_blocker: DcBlockerFilter::default(),
            mixer: EqualLoudnessDryWetMixer::default(),
            input_peak_env: 0.0,
            output_peak_env: 0.0,
            harmonic_activity_env: 0.0,
            meter_release_coeff: 0.999,
            processed_samples: 0,
        };
        instance.apply_config(config, true);
        Ok(instance)
    }

    fn apply_config(&mut self, c: TubeTriodeConfig, reset_os: bool) {
        let p = c.model.profile();
        let os_changed = reset_os || self.config.oversampling_enabled != c.oversampling_enabled;
        self.config = c;
        self.drive_linear = db_to_linear(c.drive_db);
        let sr = c.sample_rate_hz;
        let proc_sr = if c.oversampling_enabled { sr * 2.0 } else { sr };
        self.dry_delay.set_delay(if c.oversampling_enabled {
            HALFBAND_LATENCY_BASE_SAMPLES
        } else {
            0
        });
        if os_changed {
            self.oversampler.reset();
            self.dry_delay.reset();
        }
        self.sag_tracker.configure(
            proc_sr,
            c.bias_resting,
            c.sag_depth,
            c.sag_attack_ms,
            c.sag_release_ms,
            p,
        );
        self.waveshaper
            .configure(p, c.asymmetry, c.even_harmonic_mix, c.odd_harmonic_mix);
        self.warmth_filter
            .configure(sr, p.miller_base_hz, c.warmth_tilt);
        self.dc_blocker.configure(sr, c.dc_blocker_hz);
        self.mixer
            .configure(c.wet_mix, c.drive_db, c.output_trim_db, c.auto_gain_comp);
        self.meter_release_coeff = clamp_f64(exp_f64(-1.0 / (0.12 * sr)), 0.90, 0.9999);
    }

    pub fn update_config(&mut self, config: TubeTriodeConfig) -> Result<(), TubeTriodeError> {
        config.validate()?;
        self.apply_config(config, false);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.oversampler.reset();
        self.dry_delay.reset();
        self.sag_tracker.reset();
        self.warmth_filter.reset();
        self.dc_blocker.reset();
        self.input_peak_env = 0.0;
        self.output_peak_env = 0.0;
        self.harmonic_activity_env = 0.0;
        self.processed_samples = 0;
    }

    pub fn config(&self) -> TubeTriodeConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        if self.config.oversampling_enabled {
            self.oversampler.latency_samples()
        } else {
            0
        }
    }

    #[inline]
    fn shape_step(&mut self, sample: f64, external_detector: Option<f64>) -> f64 {
        let driven = sample * self.drive_linear;
        let det = match external_detector {
            Some(ext) => ext * self.drive_linear,
            None => driven,
        };
        let (bias, plate_gain) = self.sag_tracker.update(det);
        self.waveshaper.shape(driven, bias, plate_gain)
    }

    #[inline]
    fn process_with_external_detector(
        &mut self,
        input: f64,
        external_detector: Option<f64>,
    ) -> f64 {
        let clean_in = flush_denormal_f64(input);
        let dry_aligned = self.dry_delay.process(clean_in);
        let wet_raw = if self.config.oversampling_enabled {
            let up = self.oversampler.upsample_pair(clean_in);
            let s0 = self.shape_step(up[0], external_detector);
            let s1 = self.shape_step(up[1], external_detector);
            self.oversampler.downsample_pair([s0, s1])
        } else {
            self.shape_step(clean_in, external_detector)
        };

        let warmed = self.warmth_filter.process(wet_raw);
        let dc_free = self.dc_blocker.process(warmed);
        let output = self.mixer.mix(dry_aligned, dc_free);

        let in_abs = clean_in.abs();
        let out_abs = output.abs();
        self.input_peak_env = if in_abs > self.input_peak_env {
            in_abs
        } else {
            flush_denormal_f64(self.meter_release_coeff * self.input_peak_env)
        };
        self.output_peak_env = if out_abs > self.output_peak_env {
            out_abs
        } else {
            flush_denormal_f64(self.meter_release_coeff * self.output_peak_env)
        };

        let nonlinear_delta = (dc_free * self.mixer.auto_comp_gain() - dry_aligned).abs();
        let activity = clamp_f64(nonlinear_delta / (dry_aligned.abs() + 0.05), 0.0, 1.0);
        self.harmonic_activity_env = flush_denormal_f64(
            self.meter_release_coeff * self.harmonic_activity_env
                + (1.0 - self.meter_release_coeff) * activity,
        );
        self.processed_samples = self.processed_samples.saturating_add(1);
        output
    }

    #[inline]
    pub fn process_sample_f64(&mut self, input: f64) -> f64 {
        self.process_with_external_detector(input, None)
    }

    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        self.process_sample_f64(sanitize_sample_f32(input)) as f32
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), TubeTriodeError> {
        if input.len() != output.len() {
            return Err(TubeTriodeError::BufferLengthMismatch);
        }
        let mut idx = 0usize;
        while idx < input.len() {
            output[idx] = self.process_sample(input[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) {
        let mut idx = 0usize;
        while idx < buffer.len() {
            buffer[idx] = self.process_sample(buffer[idx]);
            idx += 1;
        }
    }

    pub fn telemetry(&self) -> TubeTriodeTelemetry {
        TubeTriodeTelemetry {
            input_peak_db: linear_to_db(self.input_peak_env) as f32,
            output_peak_db: linear_to_db(self.output_peak_env) as f32,
            drive_linear: self.drive_linear as f32,
            current_bias: self.sag_tracker.current_bias() as f32,
            bias_sag_amount: self.sag_tracker.current_sag_amount() as f32,
            plate_sag_db: linear_to_db(self.sag_tracker.plate_sag_gain()) as f32,
            estimated_dc_offset: self.dc_blocker.estimated_dc_offset() as f32,
            harmonic_activity: self.harmonic_activity_env as f32,
            processed_samples: self.processed_samples,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StereoTubeTelemetry {
    pub left: TubeTriodeTelemetry,
    pub right: TubeTriodeTelemetry,
    pub stereo_sag_link: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct TubeTriodeSaturatorStereo {
    left: TubeTriodeSaturatorMono,
    right: TubeTriodeSaturatorMono,
    stereo_sag_link: f64,
}

impl TubeTriodeSaturatorStereo {
    pub fn new(config: TubeTriodeConfig, stereo_sag_link: f64) -> Result<Self, TubeTriodeError> {
        check_range(
            stereo_sag_link,
            0.0,
            1.0,
            TubeTriodeError::InvalidStereoLink,
        )?;
        Ok(Self {
            left: TubeTriodeSaturatorMono::new(config)?,
            right: TubeTriodeSaturatorMono::new(config)?,
            stereo_sag_link,
        })
    }

    pub fn set_stereo_sag_link(&mut self, stereo_sag_link: f64) -> Result<(), TubeTriodeError> {
        check_range(
            stereo_sag_link,
            0.0,
            1.0,
            TubeTriodeError::InvalidStereoLink,
        )?;
        self.stereo_sag_link = stereo_sag_link;
        Ok(())
    }

    pub fn stereo_sag_link(&self) -> f64 {
        self.stereo_sag_link
    }

    pub fn update_config(&mut self, config: TubeTriodeConfig) -> Result<(), TubeTriodeError> {
        config.validate()?;
        self.left.update_config(config)?;
        self.right.update_config(config)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn latency_samples(&self) -> usize {
        self.left.latency_samples()
    }

    #[inline]
    pub fn process_frame(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let l = sanitize_sample_f32(left_in);
        let r = sanitize_sample_f32(right_in);
        if self.stereo_sag_link <= 1.0e-9 {
            return (
                self.left.process_sample_f64(l) as f32,
                self.right.process_sample_f64(r) as f32,
            );
        }
        let linked_mag = 0.5 * (l.abs() + r.abs()) + 0.5 * l.abs().max(r.abs());
        let det_l = (1.0 - self.stereo_sag_link) * l.abs() + self.stereo_sag_link * linked_mag;
        let det_r = (1.0 - self.stereo_sag_link) * r.abs() + self.stereo_sag_link * linked_mag;
        (
            self.left.process_with_external_detector(l, Some(det_l)) as f32,
            self.right.process_with_external_detector(r, Some(det_r)) as f32,
        )
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), TubeTriodeError> {
        if left_in.len() != right_in.len() || left_out.len() != right_out.len() {
            return Err(TubeTriodeError::ChannelBufferLengthMismatch);
        }
        if left_in.len() != left_out.len() {
            return Err(TubeTriodeError::BufferLengthMismatch);
        }
        let mut idx = 0usize;
        while idx < left_in.len() {
            let (l, r) = self.process_frame(left_in[idx], right_in[idx]);
            left_out[idx] = l;
            right_out[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TubeTriodeError> {
        if left.len() != right.len() {
            return Err(TubeTriodeError::ChannelBufferLengthMismatch);
        }
        let mut idx = 0usize;
        while idx < left.len() {
            let (l, r) = self.process_frame(left[idx], right[idx]);
            left[idx] = l;
            right[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> StereoTubeTelemetry {
        StereoTubeTelemetry {
            left: self.left.telemetry(),
            right: self.right.telemetry(),
            stereo_sag_link: self.stereo_sag_link as f32,
        }
    }
}

#[cfg(test)]
mod tests;
