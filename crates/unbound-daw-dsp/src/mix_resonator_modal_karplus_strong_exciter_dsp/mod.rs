#![cfg_attr(not(test), no_std)]

#[cfg(test)]
mod tests;

use core::f64::consts::{LN_2, PI, TAU};
use core::fmt;

const MAX_DELAY_LEN: usize = 4096;
const DELAY_MASK: usize = MAX_DELAY_LEN - 1;
const MAX_DISPERSION_STAGES: usize = 4;
const MAX_MODAL_MODES: usize = 8;
const MAX_COMB_LEN: usize = 512;
const COMB_MASK: usize = MAX_COMB_LEN - 1;
const ESTIMATE_BUF_LEN: usize = 1024;
const ESTIMATE_MASK: usize = ESTIMATE_BUF_LEN - 1;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 192_000.0;
const MIN_FREQ_HZ: f64 = 20.0;
const MAX_FREQ_HZ: f64 = 12_000.0;
const MIN_PLUCK_POS: f64 = 0.04;
const MAX_PLUCK_POS: f64 = 0.5;
const MIN_DECAY_SEC: f64 = 0.05;
const MAX_DECAY_SEC: f64 = 30.0;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const OUTPUT_LIMIT: f64 = 4.0;
const DEFAULT_A4_HZ: f64 = 440.0;

#[inline]
fn flush_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

#[inline]
fn flush_f32(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < 1.0e-24 {
        0.0
    } else {
        x
    }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

#[inline]
fn round_f64(x: f64) -> f64 {
    floor_f64(x + 0.5)
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut g = f64::from_bits(guess_bits);
    let mut i = 0;
    while i < 6 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn sin_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let turns = round_f64(x / TAU);
    let mut r = x - turns * TAU;
    let half_pi = PI * 0.5;
    if r > half_pi {
        r = PI - r;
    } else if r < -half_pi {
        r = -PI - r;
    }
    let r2 = r * r;
    let c1 = 1.0;
    let c3 = -1.0 / 6.0;
    let c5 = 1.0 / 120.0;
    let c7 = -1.0 / 5_040.0;
    let c9 = 1.0 / 362_880.0;
    let c11 = -1.0 / 39_916_800.0;
    let c13 = 1.0 / 6_227_020_800.0;
    let c15 = -1.0 / 1_307_674_368_000.0;
    let c17 = 1.0 / 355_687_428_096_000.0;
    let poly =
        (((((((c17 * r2 + c15) * r2 + c13) * r2 + c11) * r2 + c9) * r2 + c7) * r2 + c5) * r2 + c3)
            * r2
            + c1;
    r * poly
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + PI * 0.5)
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::INFINITY;
    }
    let k = round_f64(x / LN_2);
    let r = x - k * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 14 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let ki = k as i64;
    let exp_bits = ((ki + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp_unbiased = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp_unbiased as f64;
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        e += 1.0;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut acc = t;
    let mut k = 1;
    while k <= 12 {
        term *= t2;
        acc += term / ((2 * k + 1) as f64);
        k += 1;
    }
    2.0 * acc + e * LN_2
}

fn pow_f64(base: f64, exp: f64) -> f64 {
    if base <= 0.0 {
        return 0.0;
    }
    exp_f64(exp * ln_f64(base))
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0 } else { -1.0 };
    }
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let ax = abs_f64(x);
    let em = exp_f64(-2.0 * ax);
    let mag = (1.0 - em) / (1.0 + em);
    if x < 0.0 { -mag } else { mag }
}

#[inline]
fn midi_note_to_hz(midi_note: f64, a4_hz: f64) -> f64 {
    a4_hz * pow_f64(2.0, (midi_note - 69.0) / 12.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixKarplusError {
    InvalidSampleRate,
    InvalidFrequency,
    InvalidVelocity,
    InvalidPluckPosition,
    InvalidDamping,
    InvalidStiffness,
    InvalidDecaySeconds,
    InvalidBodyMix,
    InvalidModeIndex,
    InvalidModeSpec,
    InvalidMidiNote,
}

impl MixKarplusError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 192000 Hz 之间",
            Self::InvalidFrequency => "基频无效，必须在 20 至 12000 Hz 之间且小于奈奎斯特频率",
            Self::InvalidVelocity => "力度参数无效，必须在 0.0 至 1.0 之间",
            Self::InvalidPluckPosition => "拨弦位置无效，必须在 0.04 至 0.50 之间",
            Self::InvalidDamping => "阻尼系数无效，必须在 0.0 至 0.999 之间",
            Self::InvalidStiffness => "色散刚度参数无效，必须在 0.0 至 0.95 之间",
            Self::InvalidDecaySeconds => "衰减时间无效，必须在 0.05 至 30.0 秒之间",
            Self::InvalidBodyMix => "共鸣体干湿比无效，必须在 0.0 至 1.0 之间",
            Self::InvalidModeIndex => "模态索引越界，仅支持 0 至 7",
            Self::InvalidModeSpec => "模态规格无效，频率、Q 值与增益必须为有限正值或有效增益",
            Self::InvalidMidiNote => "MIDI 音高无效，必须在 12.0 至 127.0 之间",
        }
    }
}

impl fmt::Display for MixKarplusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for MixKarplusError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    LagrangeCubic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExcitationShape {
    FilteredNoise,
    TriangularPluck,
    HybridBurst,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyPreset {
    AcousticGuitar,
    CelloChamber,
    MetallicPlate,
    WarmWoodBox,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModalModeSpec {
    pub freq_hz: f64,
    pub q: f64,
    pub gain: f64,
    pub pan: f64,
}

impl ModalModeSpec {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), MixKarplusError> {
        let nyquist = sample_rate_hz * 0.49;
        if !self.freq_hz.is_finite() || self.freq_hz < 20.0 || self.freq_hz > nyquist {
            return Err(MixKarplusError::InvalidModeSpec);
        }
        if !self.q.is_finite() || self.q < 0.25 || self.q > 60.0 {
            return Err(MixKarplusError::InvalidModeSpec);
        }
        if !self.gain.is_finite() || abs_f64(self.gain) > 4.0 {
            return Err(MixKarplusError::InvalidModeSpec);
        }
        if !self.pan.is_finite() || self.pan < -1.0 || self.pan > 1.0 {
            return Err(MixKarplusError::InvalidModeSpec);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KarplusExciterConfig {
    pub sample_rate_hz: f64,
    pub freq_hz: f64,
    pub pluck_position: f64,
    pub damping: f64,
    pub stiffness: f64,
    pub decay_seconds: f64,
    pub brightness: f64,
    pub drive: f64,
    pub body_mix: f64,
    pub body_preset: BodyPreset,
    pub interpolation: InterpolationMode,
    pub excitation_shape: ExcitationShape,
    pub dispersion_stages: usize,
    pub a4_reference_hz: f64,
}

impl Default for KarplusExciterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            freq_hz: 220.0,
            pluck_position: 0.21,
            damping: 0.35,
            stiffness: 0.18,
            decay_seconds: 2.4,
            brightness: 0.68,
            drive: 0.15,
            body_mix: 0.42,
            body_preset: BodyPreset::AcousticGuitar,
            interpolation: InterpolationMode::LagrangeCubic,
            excitation_shape: ExcitationShape::HybridBurst,
            dispersion_stages: 2,
            a4_reference_hz: DEFAULT_A4_HZ,
        }
    }
}

impl KarplusExciterConfig {
    pub fn validate(&self) -> Result<(), MixKarplusError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(MixKarplusError::InvalidSampleRate);
        }
        let max_f = MAX_FREQ_HZ.min(self.sample_rate_hz * 0.45);
        if !self.freq_hz.is_finite() || self.freq_hz < MIN_FREQ_HZ || self.freq_hz > max_f {
            return Err(MixKarplusError::InvalidFrequency);
        }
        if !self.pluck_position.is_finite()
            || self.pluck_position < MIN_PLUCK_POS
            || self.pluck_position > MAX_PLUCK_POS
        {
            return Err(MixKarplusError::InvalidPluckPosition);
        }
        if !self.damping.is_finite() || self.damping < 0.0 || self.damping > 0.999 {
            return Err(MixKarplusError::InvalidDamping);
        }
        if !self.stiffness.is_finite() || self.stiffness < 0.0 || self.stiffness > 0.95 {
            return Err(MixKarplusError::InvalidStiffness);
        }
        if !self.decay_seconds.is_finite()
            || self.decay_seconds < MIN_DECAY_SEC
            || self.decay_seconds > MAX_DECAY_SEC
        {
            return Err(MixKarplusError::InvalidDecaySeconds);
        }
        if !self.body_mix.is_finite() || self.body_mix < 0.0 || self.body_mix > 1.0 {
            return Err(MixKarplusError::InvalidBodyMix);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KarplusTelemetry {
    pub target_freq_hz: f64,
    pub smoothed_freq_hz: f64,
    pub estimated_freq_hz: f64,
    pub delay_samples: f64,
    pub dispersion_delay_samples: f64,
    pub feedback_gain: f64,
    pub rms_energy: f64,
    pub peak_level: f64,
    pub pluck_comb_samples: usize,
    pub active_modes: usize,
    pub total_samples: u64,
}

#[derive(Clone, Copy, Debug)]
struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(seed: u64) -> Self {
        let s = if seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            seed
        };
        Self { state: s }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn next_bipolar(&mut self) -> f64 {
        let v = (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64);
        v * 2.0 - 1.0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DampingFilter {
    coeff: f64,
    prev_out: f64,
    prev_in: f64,
}

impl DampingFilter {
    pub fn new(coeff: f64) -> Self {
        Self {
            coeff: clamp_f64(coeff, 0.0, 0.999),
            prev_out: 0.0,
            prev_in: 0.0,
        }
    }

    pub fn set_coeff(&mut self, coeff: f64) {
        self.coeff = clamp_f64(coeff, 0.0, 0.999);
    }

    pub fn coeff(&self) -> f64 {
        self.coeff
    }

    pub fn phase_delay_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let w = TAU * clamp_f64(freq_hz / sample_rate_hz, 1.0e-5, 0.45);
        let a = self.coeff;
        let num = (1.0 - a) * sin_f64(w);
        let den = 1.0 - a * cos_f64(w);
        let ks_blend = 0.5 * (1.0 - a);
        let pd = if den > 1.0e-9 {
            abs_f64(num / den) / w
        } else {
            0.5
        };
        clamp_f64(0.5 * a + ks_blend + 0.25 * pd, 0.0, 2.0)
    }

    pub fn process(&mut self, x: f64) -> f64 {
        let avg = 0.5 * (x + self.prev_in);
        let y = (1.0 - self.coeff) * avg + self.coeff * self.prev_out;
        self.prev_in = flush_f64(x);
        self.prev_out = flush_f64(y);
        self.prev_out
    }

    pub fn reset(&mut self) {
        self.prev_out = 0.0;
        self.prev_in = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DispersionAllpass {
    coeff: f64,
    z1: f64,
}

impl DispersionAllpass {
    pub fn new(coeff: f64) -> Self {
        Self {
            coeff: clamp_f64(coeff, -0.95, 0.95),
            z1: 0.0,
        }
    }

    pub fn set_coeff(&mut self, coeff: f64) {
        self.coeff = clamp_f64(coeff, -0.95, 0.95);
    }

    pub fn coeff(&self) -> f64 {
        self.coeff
    }

    pub fn phase_delay_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let a = self.coeff;
        if abs_f64(a) < 1.0e-6 {
            return 1.0;
        }
        let w = TAU * clamp_f64(freq_hz / sample_rate_hz, 1.0e-5, 0.45);
        let sw = sin_f64(w);
        let cw = cos_f64(w);
        let num = (1.0 - a * a) * sw;
        let den = (1.0 + a * a) * cw + 2.0 * a;
        let phase_step = if abs_f64(den) > 1.0e-9 {
            num / den
        } else {
            0.0
        };
        let gd = (1.0 - a * a) / (1.0 + a * a + 2.0 * a * cw);
        clamp_f64(0.85 * gd + 0.15 * abs_f64(phase_step / w), 0.05, 8.0)
    }

    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.coeff * x + self.z1;
        self.z1 = flush_f64(x - self.coeff * y);
        flush_f64(y)
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    r: f64,
    x1: f64,
    y1: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let r = clamp_f64(1.0 - TAU * cutoff_hz / sample_rate_hz, 0.98, 0.9999);
        Self {
            r,
            x1: 0.0,
            y1: 0.0,
        }
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = flush_f64(x);
        self.y1 = flush_f64(y);
        self.y1
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

#[derive(Clone, Debug)]
pub struct PluckCombFilter {
    buf: [f64; MAX_COMB_LEN],
    write_idx: usize,
    delay_samples: usize,
    position: f64,
    depth: f64,
}

impl PluckCombFilter {
    pub fn new(delay_samples: usize, position: f64, depth: f64) -> Self {
        Self {
            buf: [0.0; MAX_COMB_LEN],
            write_idx: 0,
            delay_samples: delay_samples.clamp(1, MAX_COMB_LEN - 1),
            position: clamp_f64(position, MIN_PLUCK_POS, MAX_PLUCK_POS),
            depth: clamp_f64(depth, 0.0, 1.0),
        }
    }

    pub fn configure(&mut self, period_samples: f64, position: f64) {
        self.position = clamp_f64(position, MIN_PLUCK_POS, MAX_PLUCK_POS);
        let raw = round_f64(period_samples * self.position) as usize;
        self.delay_samples = raw.clamp(1, MAX_COMB_LEN - 1);
    }

    pub fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    pub fn process(&mut self, x: f64) -> f64 {
        self.buf[self.write_idx] = x;
        let read_idx = (self.write_idx + MAX_COMB_LEN - self.delay_samples) & COMB_MASK;
        let delayed = self.buf[read_idx];
        self.write_idx = (self.write_idx + 1) & COMB_MASK;
        flush_f64(x - self.depth * delayed)
    }

    pub fn reset(&mut self) {
        self.buf = [0.0; MAX_COMB_LEN];
        self.write_idx = 0;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BiquadResonator {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    s1: f64,
    s2: f64,
    gain: f64,
    pan: f64,
    enabled: bool,
}

impl BiquadResonator {
    pub fn disabled() -> Self {
        Self {
            b0: 0.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            s1: 0.0,
            s2: 0.0,
            gain: 0.0,
            pan: 0.0,
            enabled: false,
        }
    }

    pub fn set_bpf(
        &mut self,
        sample_rate_hz: f64,
        spec: ModalModeSpec,
    ) -> Result<(), MixKarplusError> {
        spec.validate(sample_rate_hz)?;
        let w0 = TAU * spec.freq_hz / sample_rate_hz;
        let alpha = sin_f64(w0) / (2.0 * spec.q);
        let cw = cos_f64(w0);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = (alpha * inv_a0) * spec.gain;
        self.b1 = 0.0;
        self.b2 = -self.b0;
        self.a1 = (-2.0 * cw) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
        self.gain = spec.gain;
        self.pan = spec.pan;
        self.enabled = abs_f64(spec.gain) > 1.0e-6;
        Ok(())
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn pan(&self) -> f64 {
        self.pan
    }

    pub fn process(&mut self, x: f64) -> f64 {
        if !self.enabled {
            return 0.0;
        }
        let y = self.b0 * x + self.s1;
        self.s1 = flush_f64(self.b1 * x - self.a1 * y + self.s2);
        self.s2 = flush_f64(self.b2 * x - self.a2 * y);
        flush_f64(y)
    }

    pub fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }
}

#[derive(Clone, Debug)]
pub struct ModalBodyBank {
    sample_rate_hz: f64,
    modes: [BiquadResonator; MAX_MODAL_MODES],
    specs: [ModalModeSpec; MAX_MODAL_MODES],
    preset: BodyPreset,
    active_count: usize,
}

impl ModalBodyBank {
    pub fn new(sample_rate_hz: f64, preset: BodyPreset) -> Self {
        let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let default_spec = ModalModeSpec {
            freq_hz: 200.0,
            q: 4.0,
            gain: 0.0,
            pan: 0.0,
        };
        let mut bank = Self {
            sample_rate_hz: sr,
            modes: [BiquadResonator::disabled(); MAX_MODAL_MODES],
            specs: [default_spec; MAX_MODAL_MODES],
            preset,
            active_count: 0,
        };
        bank.apply_preset(preset);
        bank
    }

    pub fn apply_preset(&mut self, preset: BodyPreset) {
        self.preset = preset;
        let list = match preset {
            BodyPreset::AcousticGuitar => [
                ModalModeSpec {
                    freq_hz: 98.0,
                    q: 7.5,
                    gain: 0.90,
                    pan: -0.25,
                },
                ModalModeSpec {
                    freq_hz: 196.0,
                    q: 9.0,
                    gain: 0.85,
                    pan: 0.22,
                },
                ModalModeSpec {
                    freq_hz: 285.0,
                    q: 11.0,
                    gain: 0.62,
                    pan: -0.35,
                },
                ModalModeSpec {
                    freq_hz: 410.0,
                    q: 10.5,
                    gain: 0.55,
                    pan: 0.30,
                },
                ModalModeSpec {
                    freq_hz: 580.0,
                    q: 8.5,
                    gain: 0.44,
                    pan: -0.18,
                },
                ModalModeSpec {
                    freq_hz: 920.0,
                    q: 7.0,
                    gain: 0.36,
                    pan: 0.28,
                },
                ModalModeSpec {
                    freq_hz: 1580.0,
                    q: 6.5,
                    gain: 0.26,
                    pan: -0.40,
                },
                ModalModeSpec {
                    freq_hz: 2650.0,
                    q: 5.0,
                    gain: 0.18,
                    pan: 0.38,
                },
            ],
            BodyPreset::CelloChamber => [
                ModalModeSpec {
                    freq_hz: 68.0,
                    q: 9.0,
                    gain: 0.95,
                    pan: -0.20,
                },
                ModalModeSpec {
                    freq_hz: 132.0,
                    q: 10.0,
                    gain: 0.88,
                    pan: 0.20,
                },
                ModalModeSpec {
                    freq_hz: 215.0,
                    q: 12.0,
                    gain: 0.72,
                    pan: -0.30,
                },
                ModalModeSpec {
                    freq_hz: 345.0,
                    q: 9.5,
                    gain: 0.58,
                    pan: 0.26,
                },
                ModalModeSpec {
                    freq_hz: 520.0,
                    q: 8.0,
                    gain: 0.45,
                    pan: -0.25,
                },
                ModalModeSpec {
                    freq_hz: 780.0,
                    q: 7.5,
                    gain: 0.32,
                    pan: 0.32,
                },
                ModalModeSpec {
                    freq_hz: 1240.0,
                    q: 6.0,
                    gain: 0.22,
                    pan: -0.35,
                },
                ModalModeSpec {
                    freq_hz: 1980.0,
                    q: 5.5,
                    gain: 0.14,
                    pan: 0.35,
                },
            ],
            BodyPreset::MetallicPlate => [
                ModalModeSpec {
                    freq_hz: 320.0,
                    q: 22.0,
                    gain: 0.55,
                    pan: -0.55,
                },
                ModalModeSpec {
                    freq_hz: 547.0,
                    q: 26.0,
                    gain: 0.52,
                    pan: 0.48,
                },
                ModalModeSpec {
                    freq_hz: 812.0,
                    q: 28.0,
                    gain: 0.48,
                    pan: -0.40,
                },
                ModalModeSpec {
                    freq_hz: 1189.0,
                    q: 30.0,
                    gain: 0.44,
                    pan: 0.52,
                },
                ModalModeSpec {
                    freq_hz: 1693.0,
                    q: 24.0,
                    gain: 0.38,
                    pan: -0.30,
                },
                ModalModeSpec {
                    freq_hz: 2341.0,
                    q: 20.0,
                    gain: 0.32,
                    pan: 0.36,
                },
                ModalModeSpec {
                    freq_hz: 3120.0,
                    q: 18.0,
                    gain: 0.26,
                    pan: -0.50,
                },
                ModalModeSpec {
                    freq_hz: 4190.0,
                    q: 15.0,
                    gain: 0.20,
                    pan: 0.44,
                },
            ],
            BodyPreset::WarmWoodBox => [
                ModalModeSpec {
                    freq_hz: 145.0,
                    q: 6.0,
                    gain: 0.85,
                    pan: -0.15,
                },
                ModalModeSpec {
                    freq_hz: 270.0,
                    q: 7.0,
                    gain: 0.78,
                    pan: 0.15,
                },
                ModalModeSpec {
                    freq_hz: 430.0,
                    q: 6.5,
                    gain: 0.60,
                    pan: -0.22,
                },
                ModalModeSpec {
                    freq_hz: 660.0,
                    q: 5.5,
                    gain: 0.42,
                    pan: 0.22,
                },
                ModalModeSpec {
                    freq_hz: 980.0,
                    q: 4.5,
                    gain: 0.28,
                    pan: -0.18,
                },
                ModalModeSpec {
                    freq_hz: 1420.0,
                    q: 4.0,
                    gain: 0.18,
                    pan: 0.18,
                },
                ModalModeSpec {
                    freq_hz: 2100.0,
                    q: 3.5,
                    gain: 0.10,
                    pan: -0.12,
                },
                ModalModeSpec {
                    freq_hz: 3000.0,
                    q: 3.0,
                    gain: 0.05,
                    pan: 0.12,
                },
            ],
            BodyPreset::Custom => self.specs,
        };

        let mut active = 0;
        let mut i = 0;
        while i < MAX_MODAL_MODES {
            let mut spec = list[i];
            let max_f = self.sample_rate_hz * 0.45;
            if spec.freq_hz > max_f {
                spec.freq_hz = max_f;
            }
            if spec.freq_hz < 20.0 {
                spec.freq_hz = 20.0;
            }
            self.specs[i] = spec;
            if self.modes[i].set_bpf(self.sample_rate_hz, spec).is_ok()
                && self.modes[i].is_enabled()
            {
                active += 1;
            }
            i += 1;
        }
        self.active_count = active;
    }

    pub fn set_mode(&mut self, index: usize, spec: ModalModeSpec) -> Result<(), MixKarplusError> {
        if index >= MAX_MODAL_MODES {
            return Err(MixKarplusError::InvalidModeIndex);
        }
        self.modes[index].set_bpf(self.sample_rate_hz, spec)?;
        self.specs[index] = spec;
        self.preset = BodyPreset::Custom;
        let mut active = 0;
        let mut i = 0;
        while i < MAX_MODAL_MODES {
            if self.modes[i].is_enabled() {
                active += 1;
            }
            i += 1;
        }
        self.active_count = active;
        Ok(())
    }

    pub fn active_modes(&self) -> usize {
        self.active_count
    }

    pub fn preset(&self) -> BodyPreset {
        self.preset
    }

    pub fn process_mono(&mut self, x: f64) -> f64 {
        let mut sum = 0.0;
        let mut i = 0;
        while i < MAX_MODAL_MODES {
            sum += self.modes[i].process(x);
            i += 1;
        }
        flush_f64(sum * 0.45)
    }

    pub fn process_stereo(&mut self, x: f64) -> (f64, f64) {
        let mut left = 0.0;
        let mut right = 0.0;
        let mut i = 0;
        while i < MAX_MODAL_MODES {
            let y = self.modes[i].process(x);
            let p = (self.modes[i].pan() + 1.0) * 0.5;
            left += y * (1.0 - p);
            right += y * p;
            i += 1;
        }
        (flush_f64(left * 0.72), flush_f64(right * 0.72))
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_MODAL_MODES {
            self.modes[i].reset();
            i += 1;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PitchTracker {
    target_hz: f64,
    current_hz: f64,
    coeff: f64,
}

impl PitchTracker {
    pub fn new(sample_rate_hz: f64, initial_hz: f64, glide_ms: f64) -> Self {
        let tau = clamp_f64(glide_ms, 0.2, 500.0) * 0.001 * sample_rate_hz;
        let coeff = exp_f64(-1.0 / tau);
        Self {
            target_hz: initial_hz,
            current_hz: initial_hz,
            coeff,
        }
    }

    pub fn set_target_hz(&mut self, hz: f64) {
        self.target_hz = hz;
    }

    pub fn snap_hz(&mut self, hz: f64) {
        self.target_hz = hz;
        self.current_hz = hz;
    }

    pub fn set_glide_ms(&mut self, sample_rate_hz: f64, glide_ms: f64) {
        let tau = clamp_f64(glide_ms, 0.2, 500.0) * 0.001 * sample_rate_hz;
        self.coeff = exp_f64(-1.0 / tau);
    }

    pub fn target_hz(&self) -> f64 {
        self.target_hz
    }

    pub fn current_hz(&self) -> f64 {
        self.current_hz
    }

    pub fn tick(&mut self) -> f64 {
        self.current_hz = self.target_hz + self.coeff * (self.current_hz - self.target_hz);
        self.current_hz
    }
}

#[derive(Clone, Debug)]
pub struct PitchEstimator {
    sample_rate_hz: f64,
    ring: [f64; ESTIMATE_BUF_LEN],
    write_idx: usize,
    filled: usize,
    last_hz: f64,
    samples_since_update: usize,
}

impl PitchEstimator {
    pub fn new(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            ring: [0.0; ESTIMATE_BUF_LEN],
            write_idx: 0,
            filled: 0,
            last_hz: 0.0,
            samples_since_update: 0,
        }
    }

    pub fn push(&mut self, sample: f64) {
        self.ring[self.write_idx] = sample;
        self.write_idx = (self.write_idx + 1) & ESTIMATE_MASK;
        if self.filled < ESTIMATE_BUF_LEN {
            self.filled += 1;
        }
        self.samples_since_update += 1;
        if self.samples_since_update >= 256 && self.filled >= 512 {
            self.samples_since_update = 0;
            self.last_hz = self.compute_estimate();
        }
    }

    pub fn estimated_hz(&self) -> f64 {
        self.last_hz
    }

    pub fn compute_estimate(&self) -> f64 {
        if self.filled < 256 {
            return 0.0;
        }
        let window = 512usize.min(self.filled);
        let min_lag = clamp_f64(self.sample_rate_hz / 2_000.0, 4.0, 128.0) as usize;
        let max_lag = (window / 2).min(clamp_f64(self.sample_rate_hz / 50.0, 64.0, 480.0) as usize);
        if max_lag <= min_lag + 2 {
            return 0.0;
        }
        let mut energy0 = 0.0;
        let mut n = 0;
        while n < window {
            let idx = (self.write_idx + ESTIMATE_BUF_LEN - window + n) & ESTIMATE_MASK;
            let v = self.ring[idx];
            energy0 += v * v;
            n += 1;
        }
        if energy0 < 1.0e-7 {
            return 0.0;
        }
        let mut best_lag = 0usize;
        let mut best_corr = -1.0;
        let mut prev_corr = 0.0;
        let mut found_dip = false;
        let mut lag = min_lag;
        let mut corr_vals = [0.0; 512];
        while lag <= max_lag {
            let mut sum = 0.0;
            let mut e_shift = 0.0;
            let mut k = 0;
            while k < window - lag {
                let idx_a = (self.write_idx + ESTIMATE_BUF_LEN - window + k) & ESTIMATE_MASK;
                let idx_b = (idx_a + lag) & ESTIMATE_MASK;
                let a = self.ring[idx_a];
                let b = self.ring[idx_b];
                sum += a * b;
                e_shift += b * b;
                k += 1;
            }
            let denom = sqrt_f64(energy0 * e_shift);
            let corr = if denom > 1.0e-12 { sum / denom } else { 0.0 };
            corr_vals[lag] = corr;
            if corr < 0.25 {
                found_dip = true;
            }
            if found_dip && corr > best_corr && corr >= prev_corr {
                best_corr = corr;
                best_lag = lag;
            }
            prev_corr = corr;
            lag += 1;
        }
        if best_lag == 0 || best_corr < 0.35 {
            return 0.0;
        }
        let mut refined_lag = best_lag as f64;
        if best_lag > min_lag && best_lag < max_lag {
            let y1 = corr_vals[best_lag - 1];
            let y2 = corr_vals[best_lag];
            let y3 = corr_vals[best_lag + 1];
            let denom = y1 - 2.0 * y2 + y3;
            if abs_f64(denom) > 1.0e-9 {
                let delta = clamp_f64(0.5 * (y1 - y3) / denom, -0.5, 0.5);
                refined_lag += delta;
            }
        }
        self.sample_rate_hz / refined_lag
    }

    pub fn reset(&mut self) {
        self.ring = [0.0; ESTIMATE_BUF_LEN];
        self.write_idx = 0;
        self.filled = 0;
        self.last_hz = 0.0;
        self.samples_since_update = 0;
    }
}

#[derive(Clone, Debug)]
pub struct KarplusWaveguideEngine {
    config: KarplusExciterConfig,
    delay_line: [f64; MAX_DELAY_LEN],
    write_idx: usize,
    delay_samples: f64,
    dispersion_delay: f64,
    feedback_gain: f64,
    damping_filter: DampingFilter,
    dispersion: [DispersionAllpass; MAX_DISPERSION_STAGES],
    dc_blocker: DcBlocker,
    pluck_comb: PluckCombFilter,
    body_bank: ModalBodyBank,
    pitch_tracker: PitchTracker,
    pitch_estimator: PitchEstimator,
    rng: XorShift64,
    rms_env: f64,
    peak_env: f64,
    total_samples: u64,
}

impl KarplusWaveguideEngine {
    pub fn new(config: KarplusExciterConfig) -> Result<Self, MixKarplusError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let damping_filter = DampingFilter::new(config.damping);
        let dispersion_coeff = config.stiffness * 0.72;
        let dispersion = [DispersionAllpass::new(dispersion_coeff); MAX_DISPERSION_STAGES];
        let dc_blocker = DcBlocker::new(sr, 12.0);
        let pluck_comb = PluckCombFilter::new(16, config.pluck_position, 0.92);
        let body_bank = ModalBodyBank::new(sr, config.body_preset);
        let pitch_tracker = PitchTracker::new(sr, config.freq_hz, 8.0);
        let pitch_estimator = PitchEstimator::new(sr);
        let mut engine = Self {
            config,
            delay_line: [0.0; MAX_DELAY_LEN],
            write_idx: 0,
            delay_samples: 100.0,
            dispersion_delay: 0.0,
            feedback_gain: 0.995,
            damping_filter,
            dispersion,
            dc_blocker,
            pluck_comb,
            body_bank,
            pitch_tracker,
            pitch_estimator,
            rng: XorShift64::new(0x51a7_d0c3_2b91_4f6d),
            rms_env: 0.0,
            peak_env: 0.0,
            total_samples: 0,
        };
        engine.recompute_loop_params(config.freq_hz);
        Ok(engine)
    }

    fn recompute_loop_params(&mut self, freq_hz: f64) {
        let sr = self.config.sample_rate_hz;
        let max_f = MAX_FREQ_HZ.min(sr * 0.45);
        let f = clamp_f64(freq_hz, MIN_FREQ_HZ, max_f);
        let period = sr / f;

        let active_stages = self.config.dispersion_stages.min(MAX_DISPERSION_STAGES);
        let disp_coeff = self.config.stiffness * 0.72;
        let mut disp_delay = 0.0;
        let mut i = 0;
        while i < MAX_DISPERSION_STAGES {
            let c = if i < active_stages { disp_coeff } else { 0.0 };
            self.dispersion[i].set_coeff(c);
            if i < active_stages {
                disp_delay += self.dispersion[i].phase_delay_at(f, sr);
            }
            i += 1;
        }
        let damp_delay = self.damping_filter.phase_delay_at(f, sr);
        self.dispersion_delay = disp_delay;
        self.delay_samples = clamp_f64(
            period - disp_delay - damp_delay,
            2.0,
            (MAX_DELAY_LEN - 4) as f64,
        );

        let cycles_in_decay = (self.config.decay_seconds * f).max(1.0);
        let g = pow_f64(0.001, 1.0 / cycles_in_decay);
        self.feedback_gain = clamp_f64(g, 0.5, 0.9996);
        self.pluck_comb
            .configure(period, self.config.pluck_position);
    }

    fn read_delay_interpolated(&self, delay: f64) -> f64 {
        let d = clamp_f64(delay, 1.0, (MAX_DELAY_LEN - 4) as f64);
        let int_d = floor_f64(d) as usize;
        let frac = d - (int_d as f64);
        let idx0 = (self.write_idx + MAX_DELAY_LEN - int_d) & DELAY_MASK;
        let idx1 = (idx0 + MAX_DELAY_LEN - 1) & DELAY_MASK;
        match self.config.interpolation {
            InterpolationMode::Linear => {
                let x0 = self.delay_line[idx0];
                let x1 = self.delay_line[idx1];
                x0 + frac * (x1 - x0)
            }
            InterpolationMode::LagrangeCubic => {
                let idx_m1 = (idx0 + 1) & DELAY_MASK;
                let idx2 = (idx1 + MAX_DELAY_LEN - 1) & DELAY_MASK;
                let xm1 = self.delay_line[idx_m1];
                let x0 = self.delay_line[idx0];
                let x1 = self.delay_line[idx1];
                let x2 = self.delay_line[idx2];
                let c0 = -frac * (frac - 1.0) * (frac - 2.0) / 6.0;
                let c1 = (frac + 1.0) * (frac - 1.0) * (frac - 2.0) * 0.5;
                let c2 = -(frac + 1.0) * frac * (frac - 2.0) * 0.5;
                let c3 = (frac + 1.0) * frac * (frac - 1.0) / 6.0;
                c0 * xm1 + c1 * x0 + c2 * x1 + c3 * x2
            }
        }
    }

    pub fn trigger_pluck(&mut self, midi_note: f64, velocity: f64) -> Result<(), MixKarplusError> {
        if !midi_note.is_finite() || midi_note < 12.0 || midi_note > 127.0 {
            return Err(MixKarplusError::InvalidMidiNote);
        }
        let hz = midi_note_to_hz(midi_note, self.config.a4_reference_hz);
        self.trigger_pluck_hz(hz, velocity)
    }

    pub fn trigger_pluck_hz(&mut self, freq_hz: f64, velocity: f64) -> Result<(), MixKarplusError> {
        let max_f = MAX_FREQ_HZ.min(self.config.sample_rate_hz * 0.45);
        if !freq_hz.is_finite() || freq_hz < MIN_FREQ_HZ || freq_hz > max_f {
            return Err(MixKarplusError::InvalidFrequency);
        }
        if !velocity.is_finite() || velocity < 0.0 || velocity > 1.0 {
            return Err(MixKarplusError::InvalidVelocity);
        }
        self.config.freq_hz = freq_hz;
        self.pitch_tracker.snap_hz(freq_hz);
        self.recompute_loop_params(freq_hz);

        let len = (round_f64(self.delay_samples) as usize).clamp(4, MAX_DELAY_LEN - 4);
        let p_idx = clamp_f64(self.config.pluck_position, MIN_PLUCK_POS, MAX_PLUCK_POS);
        let peak_pos = (p_idx * (len as f64)).max(1.0);
        let lp_coeff = clamp_f64(1.0 - self.config.brightness * 0.85, 0.08, 0.92);
        let mut lp_state = 0.0;
        let mut dc_acc = 0.0;

        self.pluck_comb.reset();
        let mut i = 0;
        while i < len {
            let tri = if (i as f64) <= peak_pos {
                (i as f64) / peak_pos
            } else {
                ((len - i) as f64) / ((len as f64) - peak_pos).max(1.0)
            };
            let raw_noise = self.rng.next_bipolar();
            lp_state = lp_state * lp_coeff + raw_noise * (1.0 - lp_coeff);
            let exc = match self.config.excitation_shape {
                ExcitationShape::FilteredNoise => lp_state,
                ExcitationShape::TriangularPluck => tri * 2.0 - 1.0,
                ExcitationShape::HybridBurst => 0.58 * lp_state + 0.42 * (tri * 2.0 - 1.0),
            };
            let combed = self.pluck_comb.process(exc);
            let idx = (self.write_idx + MAX_DELAY_LEN - i) & DELAY_MASK;
            self.delay_line[idx] = flush_f64(self.delay_line[idx] * 0.25 + combed * velocity);
            dc_acc += self.delay_line[idx];
            i += 1;
        }
        let mean = dc_acc / (len as f64);
        i = 0;
        while i < len {
            let idx = (self.write_idx + MAX_DELAY_LEN - i) & DELAY_MASK;
            self.delay_line[idx] = flush_f64(self.delay_line[idx] - mean);
            i += 1;
        }
        Ok(())
    }

    pub fn set_pitch_hz(&mut self, freq_hz: f64) -> Result<(), MixKarplusError> {
        let max_f = MAX_FREQ_HZ.min(self.config.sample_rate_hz * 0.45);
        if !freq_hz.is_finite() || freq_hz < MIN_FREQ_HZ || freq_hz > max_f {
            return Err(MixKarplusError::InvalidFrequency);
        }
        self.config.freq_hz = freq_hz;
        self.pitch_tracker.set_target_hz(freq_hz);
        Ok(())
    }

    pub fn set_pluck_position(&mut self, position: f64) -> Result<(), MixKarplusError> {
        if !position.is_finite() || position < MIN_PLUCK_POS || position > MAX_PLUCK_POS {
            return Err(MixKarplusError::InvalidPluckPosition);
        }
        self.config.pluck_position = position;
        self.recompute_loop_params(self.pitch_tracker.current_hz());
        Ok(())
    }

    pub fn set_damping(&mut self, damping: f64) -> Result<(), MixKarplusError> {
        if !damping.is_finite() || damping < 0.0 || damping > 0.999 {
            return Err(MixKarplusError::InvalidDamping);
        }
        self.config.damping = damping;
        self.damping_filter.set_coeff(damping);
        self.recompute_loop_params(self.pitch_tracker.current_hz());
        Ok(())
    }

    pub fn set_stiffness(&mut self, stiffness: f64) -> Result<(), MixKarplusError> {
        if !stiffness.is_finite() || stiffness < 0.0 || stiffness > 0.95 {
            return Err(MixKarplusError::InvalidStiffness);
        }
        self.config.stiffness = stiffness;
        self.recompute_loop_params(self.pitch_tracker.current_hz());
        Ok(())
    }

    pub fn set_decay_seconds(&mut self, seconds: f64) -> Result<(), MixKarplusError> {
        if !seconds.is_finite() || seconds < MIN_DECAY_SEC || seconds > MAX_DECAY_SEC {
            return Err(MixKarplusError::InvalidDecaySeconds);
        }
        self.config.decay_seconds = seconds;
        self.recompute_loop_params(self.pitch_tracker.current_hz());
        Ok(())
    }

    pub fn set_body_mix(&mut self, mix: f64) -> Result<(), MixKarplusError> {
        if !mix.is_finite() || mix < 0.0 || mix > 1.0 {
            return Err(MixKarplusError::InvalidBodyMix);
        }
        self.config.body_mix = mix;
        Ok(())
    }

    pub fn set_body_preset(&mut self, preset: BodyPreset) {
        self.config.body_preset = preset;
        self.body_bank.apply_preset(preset);
    }

    pub fn set_custom_mode(
        &mut self,
        index: usize,
        spec: ModalModeSpec,
    ) -> Result<(), MixKarplusError> {
        self.body_bank.set_mode(index, spec)?;
        self.config.body_preset = BodyPreset::Custom;
        Ok(())
    }

    pub fn set_glide_ms(&mut self, glide_ms: f64) {
        self.pitch_tracker
            .set_glide_ms(self.config.sample_rate_hz, glide_ms);
    }

    fn step_waveguide(&mut self, external_input: f64) -> f64 {
        let prev_hz = self.pitch_tracker.current_hz();
        let next_hz = self.pitch_tracker.tick();
        if abs_f64(next_hz - prev_hz) > 1.0e-4 {
            self.recompute_loop_params(next_hz);
        }
        let delayed = self.read_delay_interpolated(self.delay_samples);
        let damped = self.damping_filter.process(delayed);
        let active_stages = self.config.dispersion_stages.min(MAX_DISPERSION_STAGES);
        let mut sig = damped;
        let mut i = 0;
        while i < active_stages {
            sig = self.dispersion[i].process(sig);
            i += 1;
        }
        let cleaned = self.dc_blocker.process(sig);
        let driven = if self.config.drive > 1.0e-6 {
            let g = 1.0 + self.config.drive * 2.5;
            tanh_f64(cleaned * g) / g
        } else {
            tanh_f64(cleaned)
        };
        let ext = if external_input.is_finite() {
            clamp_f64(external_input, -4.0, 4.0)
        } else {
            0.0
        };
        let write_val = flush_f64(driven * self.feedback_gain + ext);
        self.delay_line[self.write_idx] = clamp_f64(write_val, -OUTPUT_LIMIT, OUTPUT_LIMIT);
        self.write_idx = (self.write_idx + 1) & DELAY_MASK;
        self.pitch_estimator.push(delayed);
        delayed
    }

    fn update_meters(&mut self, sample: f64) {
        let a = abs_f64(sample);
        self.rms_env = self.rms_env * 0.995 + (sample * sample) * 0.005;
        if a > self.peak_env {
            self.peak_env = a;
        } else {
            self.peak_env *= 0.9992;
        }
        self.total_samples = self.total_samples.saturating_add(1);
    }

    pub fn process_sample(&mut self, external_input: f32) -> f32 {
        let dry = self.step_waveguide(external_input as f64);
        let wet = self.body_bank.process_mono(dry);
        let mix = self.config.body_mix;
        let out = clamp_f64(dry * (1.0 - mix) + wet * mix, -OUTPUT_LIMIT, OUTPUT_LIMIT);
        self.update_meters(out);
        flush_f32(out as f32)
    }

    pub fn process_stereo(&mut self, external_input: f32) -> (f32, f32) {
        let dry = self.step_waveguide(external_input as f64);
        let (wet_l, wet_r) = self.body_bank.process_stereo(dry);
        let mix = self.config.body_mix;
        let out_l = clamp_f64(dry * (1.0 - mix) + wet_l * mix, -OUTPUT_LIMIT, OUTPUT_LIMIT);
        let out_r = clamp_f64(dry * (1.0 - mix) + wet_r * mix, -OUTPUT_LIMIT, OUTPUT_LIMIT);
        self.update_meters(0.5 * (out_l + out_r));
        (flush_f32(out_l as f32), flush_f32(out_r as f32))
    }

    pub fn process_block(&mut self, input: &[f32], output: &mut [f32]) {
        let n = input.len().min(output.len());
        let mut i = 0;
        while i < n {
            output[i] = self.process_sample(input[i]);
            i += 1;
        }
    }

    pub fn process_block_stereo(&mut self, input: &[f32], left: &mut [f32], right: &mut [f32]) {
        let n = input.len().min(left.len()).min(right.len());
        let mut i = 0;
        while i < n {
            let (l, r) = self.process_stereo(input[i]);
            left[i] = l;
            right[i] = r;
            i += 1;
        }
    }

    pub fn telemetry(&self) -> KarplusTelemetry {
        KarplusTelemetry {
            target_freq_hz: self.pitch_tracker.target_hz(),
            smoothed_freq_hz: self.pitch_tracker.current_hz(),
            estimated_freq_hz: self.pitch_estimator.estimated_hz(),
            delay_samples: self.delay_samples,
            dispersion_delay_samples: self.dispersion_delay,
            feedback_gain: self.feedback_gain,
            rms_energy: sqrt_f64(self.rms_env),
            peak_level: self.peak_env,
            pluck_comb_samples: self.pluck_comb.delay_samples(),
            active_modes: self.body_bank.active_modes(),
            total_samples: self.total_samples,
        }
    }

    pub fn reset(&mut self) {
        self.delay_line = [0.0; MAX_DELAY_LEN];
        self.write_idx = 0;
        self.damping_filter.reset();
        let mut i = 0;
        while i < MAX_DISPERSION_STAGES {
            self.dispersion[i].reset();
            i += 1;
        }
        self.dc_blocker.reset();
        self.pluck_comb.reset();
        self.body_bank.reset();
        self.pitch_estimator.reset();
        self.rms_env = 0.0;
        self.peak_env = 0.0;
    }
}
