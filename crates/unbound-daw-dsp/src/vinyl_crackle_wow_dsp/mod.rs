#[cfg(test)]
mod tests;

use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_NOISE_DB: f32 = -96.0;
const MAX_NOISE_DB: f32 = -12.0;
const MIN_CRACKLE_DB: f32 = -96.0;
const MAX_CRACKLE_DB: f32 = -6.0;
const MIN_POP_DB: f32 = -96.0;
const MAX_POP_DB: f32 = 0.0;
const MIN_FLUTTER_HZ: f32 = 1.0;
const MAX_FLUTTER_HZ: f32 = 20.0;
const MIN_HF_ROLLOFF_HZ: f32 = 1500.0;
const MAX_HF_ROLLOFF_HZ: f32 = 20_000.0;
const SUBNORMAL_FLOOR: f32 = 1.0e-20;
const DELAY_LEN: usize = 2048;
const DELAY_MASK: usize = DELAY_LEN - 1;
const LN2: f32 = core::f32::consts::LN_2;
const INV_LN2: f32 = 1.442_695_1;
const DB_TO_LN: f32 = 0.115_129_255;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VinylError {
    InvalidSampleRate,
    InvalidGainDb,
    InvalidRatio,
    InvalidEccentricity,
    InvalidFlutterRate,
    InvalidRolloffHz,
    InvalidBufferLength,
    NonFiniteParameter,
}

impl fmt::Display for VinylError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 Hz 之间",
            Self::InvalidGainDb => "增益参数超出有效分贝范围",
            Self::InvalidRatio => "比例参数超出 0.0 至 1.0 范围",
            Self::InvalidEccentricity => "偏心颤音深度超出 0.0 至 1.0 范围",
            Self::InvalidFlutterRate => "颤振频率超出 1.0 至 20.0 Hz 范围",
            Self::InvalidRolloffHz => "高频滚降截止频率超出 1500 至 20000 Hz 范围",
            Self::InvalidBufferLength => "输入与输出缓冲区长度不一致",
            Self::NonFiniteParameter => "参数包含非有限数值",
        };
        f.write_str(msg)
    }
}

impl Error for VinylError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurntableSpeed {
    Rpm33,
    Rpm45,
    Rpm78,
}

impl TurntableSpeed {
    pub fn hz(self) -> f32 {
        match self {
            Self::Rpm33 => 100.0 / 180.0,
            Self::Rpm45 => 0.75,
            Self::Rpm78 => 1.3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Rpm33 => "33⅓ 转",
            Self::Rpm45 => "45 转",
            Self::Rpm78 => "78 转",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VinylWearPreset {
    Mint,
    LightWear,
    Vintage,
    Worn78,
}

impl VinylWearPreset {
    pub fn config(self) -> VinylConfig {
        match self {
            Self::Mint => VinylConfig {
                speed: TurntableSpeed::Rpm33,
                wow_depth: 0.04,
                wow_phase_offset: 0.0,
                flutter_depth: 0.03,
                flutter_rate_hz: 6.0,
                surface_noise_db: -68.0,
                rumble_db: -64.0,
                crackle_density: 0.05,
                crackle_gain_db: -48.0,
                pop_density: 0.02,
                pop_gain_db: -38.0,
                hf_rolloff_hz: 16_500.0,
                groove_warmth: 0.12,
                stereo_width: 0.55,
                dry_wet: 1.0,
                bypass: false,
                seed: 0x5649_4E59_4C30_0001,
            },
            Self::LightWear => VinylConfig {
                speed: TurntableSpeed::Rpm33,
                wow_depth: 0.14,
                wow_phase_offset: 0.15,
                flutter_depth: 0.1,
                flutter_rate_hz: 7.5,
                surface_noise_db: -54.0,
                rumble_db: -52.0,
                crackle_density: 0.22,
                crackle_gain_db: -34.0,
                pop_density: 0.1,
                pop_gain_db: -26.0,
                hf_rolloff_hz: 13_500.0,
                groove_warmth: 0.24,
                stereo_width: 0.65,
                dry_wet: 1.0,
                bypass: false,
                seed: 0x5649_4E59_4C30_0002,
            },
            Self::Vintage => VinylConfig {
                speed: TurntableSpeed::Rpm45,
                wow_depth: 0.28,
                wow_phase_offset: 0.35,
                flutter_depth: 0.2,
                flutter_rate_hz: 8.5,
                surface_noise_db: -44.0,
                rumble_db: -46.0,
                crackle_density: 0.45,
                crackle_gain_db: -26.0,
                pop_density: 0.24,
                pop_gain_db: -18.0,
                hf_rolloff_hz: 9800.0,
                groove_warmth: 0.42,
                stereo_width: 0.72,
                dry_wet: 1.0,
                bypass: false,
                seed: 0x5649_4E59_4C30_0003,
            },
            Self::Worn78 => VinylConfig {
                speed: TurntableSpeed::Rpm78,
                wow_depth: 0.46,
                wow_phase_offset: 0.6,
                flutter_depth: 0.34,
                flutter_rate_hz: 10.5,
                surface_noise_db: -34.0,
                rumble_db: -38.0,
                crackle_density: 0.75,
                crackle_gain_db: -18.0,
                pop_density: 0.5,
                pop_gain_db: -12.0,
                hf_rolloff_hz: 5200.0,
                groove_warmth: 0.62,
                stereo_width: 0.35,
                dry_wet: 1.0,
                bypass: false,
                seed: 0x5649_4E59_4C30_0004,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VinylConfig {
    pub speed: TurntableSpeed,
    pub wow_depth: f32,
    pub wow_phase_offset: f32,
    pub flutter_depth: f32,
    pub flutter_rate_hz: f32,
    pub surface_noise_db: f32,
    pub rumble_db: f32,
    pub crackle_density: f32,
    pub crackle_gain_db: f32,
    pub pop_density: f32,
    pub pop_gain_db: f32,
    pub hf_rolloff_hz: f32,
    pub groove_warmth: f32,
    pub stereo_width: f32,
    pub dry_wet: f32,
    pub bypass: bool,
    pub seed: u64,
}

impl Default for VinylConfig {
    fn default() -> Self {
        VinylWearPreset::LightWear.config()
    }
}

impl VinylConfig {
    pub fn validate(&self) -> Result<(), VinylError> {
        validate_ratio(self.wow_phase_offset)?;
        validate_ratio(self.flutter_depth)?;
        validate_ratio(self.crackle_density)?;
        validate_ratio(self.pop_density)?;
        validate_ratio(self.groove_warmth)?;
        validate_ratio(self.stereo_width)?;
        validate_ratio(self.dry_wet)?;
        if !self.wow_depth.is_finite() {
            return Err(VinylError::NonFiniteParameter);
        }
        if !(0.0..=1.0).contains(&self.wow_depth) {
            return Err(VinylError::InvalidEccentricity);
        }
        if !self.flutter_rate_hz.is_finite() {
            return Err(VinylError::NonFiniteParameter);
        }
        if !(MIN_FLUTTER_HZ..=MAX_FLUTTER_HZ).contains(&self.flutter_rate_hz) {
            return Err(VinylError::InvalidFlutterRate);
        }
        validate_gain_db(self.surface_noise_db, MIN_NOISE_DB, MAX_NOISE_DB)?;
        validate_gain_db(self.rumble_db, MIN_NOISE_DB, MAX_NOISE_DB)?;
        validate_gain_db(self.crackle_gain_db, MIN_CRACKLE_DB, MAX_CRACKLE_DB)?;
        validate_gain_db(self.pop_gain_db, MIN_POP_DB, MAX_POP_DB)?;
        if !self.hf_rolloff_hz.is_finite() {
            return Err(VinylError::NonFiniteParameter);
        }
        if !(MIN_HF_ROLLOFF_HZ..=MAX_HF_ROLLOFF_HZ).contains(&self.hf_rolloff_hz) {
            return Err(VinylError::InvalidRolloffHz);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VinylTelemetry {
    pub peak_left: f32,
    pub peak_right: f32,
    pub noise_rms: f32,
    pub crackle_count: u64,
    pub pop_count: u64,
    pub wow_offset_samples: f32,
    pub sanitized_samples: u64,
}

impl Default for VinylTelemetry {
    fn default() -> Self {
        Self {
            peak_left: 0.0,
            peak_right: 0.0,
            noise_rms: 0.0,
            crackle_count: 0,
            pop_count: 0,
            wow_offset_samples: 0.0,
            sanitized_samples: 0,
        }
    }
}

fn validate_ratio(v: f32) -> Result<(), VinylError> {
    if !v.is_finite() {
        return Err(VinylError::NonFiniteParameter);
    }
    if !(0.0..=1.0).contains(&v) {
        return Err(VinylError::InvalidRatio);
    }
    Ok(())
}

fn validate_gain_db(v: f32, min_db: f32, max_db: f32) -> Result<(), VinylError> {
    if !v.is_finite() {
        return Err(VinylError::NonFiniteParameter);
    }
    if !(min_db..=max_db).contains(&v) {
        return Err(VinylError::InvalidGainDb);
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), VinylError> {
    if !sample_rate_hz.is_finite() {
        return Err(VinylError::NonFiniteParameter);
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(VinylError::InvalidSampleRate);
    }
    Ok(())
}

fn sanitize_f32(x: f32, counter: &mut u64) -> f32 {
    if !x.is_finite() {
        *counter = counter.saturating_add(1);
        return 0.0;
    }
    if x.abs() < SUBNORMAL_FLOOR && x != 0.0 {
        *counter = counter.saturating_add(1);
        return 0.0;
    }
    x
}

fn floor_f32(x: f32) -> f32 {
    let truncated = x as i32;
    let t = truncated as f32;
    if t > x { t - 1.0 } else { t }
}

fn round_i32(x: f32) -> i32 {
    if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        (x - 0.5) as i32
    }
}

fn sin_turns(turns: f32) -> f32 {
    let mut u = turns - floor_f32(turns + 0.5);
    if u > 0.25 {
        u = 0.5 - u;
    } else if u < -0.25 {
        u = -0.5 - u;
    }
    let x = u * core::f32::consts::TAU;
    let x2 = x * x;
    x * (1.0
        + x2 * (-1.0 / 6.0 + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362_880.0)))))
}

fn fast_exp(x: f32) -> f32 {
    let clamped = x.clamp(-87.0, 88.0);
    let k = round_i32(clamped * INV_LN2);
    if k < -126 {
        return 0.0;
    }
    if k > 127 {
        return f32::MAX;
    }
    let r = clamped - (k as f32) * LN2;
    let poly = 1.0 + r * (1.0 + r * (0.5 + r * (1.0 / 6.0 + r * (1.0 / 24.0 + r / 120.0))));
    let pow2 = f32::from_bits(((k + 127) as u32) << 23);
    poly * pow2
}

fn db_to_linear(db: f32) -> f32 {
    if db <= -96.0 {
        0.0
    } else {
        fast_exp(db * DB_TO_LN)
    }
}

fn fast_tanh(x: f32) -> f32 {
    if x >= 3.0 {
        return 1.0;
    }
    if x <= -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn fast_sqrt(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g
}

fn one_pole_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let fc = cutoff_hz.clamp(1.0, sample_rate_hz * 0.45);
    fast_exp(-core::f32::consts::TAU * fc / sample_rate_hz)
}

#[derive(Debug, Clone, Copy)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit(&mut self) -> f32 {
        let top = (self.next_u64() >> 40) as u32;
        (top as f32) * (1.0 / 16_777_216.0)
    }

    fn next_bipolar(&mut self) -> f32 {
        self.next_unit() * 2.0 - 1.0
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePole {
    a1: f32,
    z1: f32,
}

impl OnePole {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        Self {
            a1: one_pole_coeff(cutoff_hz, sample_rate_hz),
            z1: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        self.a1 = one_pole_coeff(cutoff_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }

    fn process_lp(&mut self, x: f32) -> f32 {
        let y = (1.0 - self.a1) * x + self.a1 * self.z1;
        self.z1 = y;
        y
    }

    fn process_hp(&mut self, x: f32) -> f32 {
        let lp = self.process_lp(x);
        x - lp
    }
}

#[derive(Debug, Clone, Copy)]
struct DelayLine {
    buf: [f32; DELAY_LEN],
    write_pos: usize,
}

impl DelayLine {
    fn new() -> Self {
        Self {
            buf: [0.0; DELAY_LEN],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buf = [0.0; DELAY_LEN];
        self.write_pos = 0;
    }

    fn push(&mut self, sample: f32) {
        self.buf[self.write_pos] = sample;
        self.write_pos = (self.write_pos + 1) & DELAY_MASK;
    }

    fn read_cubic(&self, delay_samples: f32) -> f32 {
        let max_d = (DELAY_LEN - 4) as f32;
        let d = delay_samples.clamp(1.0, max_d);
        let d_int = floor_f32(d) as usize;
        let frac = d - (d_int as f32);

        let base = self.write_pos.wrapping_sub(d_int);
        let y0 = self.buf[base.wrapping_add(1) & DELAY_MASK];
        let y1 = self.buf[base & DELAY_MASK];
        let y2 = self.buf[base.wrapping_sub(1) & DELAY_MASK];
        let y3 = self.buf[base.wrapping_sub(2) & DELAY_MASK];

        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);

        ((c3 * frac + c2) * frac + c1) * frac + c0
    }
}

#[derive(Debug, Clone, Copy)]
struct ImpulseVoice {
    env: f32,
    decay: f32,
    phase: f32,
    phase_inc: f32,
    amp: f32,
}

impl ImpulseVoice {
    fn new() -> Self {
        Self {
            env: 0.0,
            decay: 0.99,
            phase: 0.0,
            phase_inc: 0.05,
            amp: 0.0,
        }
    }

    fn reset(&mut self) {
        self.env = 0.0;
        self.phase = 0.0;
        self.amp = 0.0;
    }

    fn trigger(&mut self, amp: f32, decay_ms: f32, freq_hz: f32, sample_rate_hz: f32) {
        self.env = 1.0;
        let samples = (decay_ms * 0.001 * sample_rate_hz).max(1.0);
        self.decay = fast_exp(-4.6 / samples);
        self.phase = 0.0;
        self.phase_inc = (freq_hz / sample_rate_hz).clamp(0.001, 0.45);
        self.amp = amp;
    }

    fn next_sample(&mut self) -> f32 {
        if self.env < 1.0e-5 {
            self.env = 0.0;
            return 0.0;
        }
        let body = sin_turns(self.phase);
        self.phase += self.phase_inc;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        let out = self.amp * self.env * (0.65 + 0.35 * body);
        self.env *= self.decay;
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct PinkState {
    b0: f32,
    b1: f32,
    b2: f32,
}

impl PinkState {
    fn new() -> Self {
        Self {
            b0: 0.0,
            b1: 0.0,
            b2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.b0 = 0.0;
        self.b1 = 0.0;
        self.b2 = 0.0;
    }

    fn process(&mut self, white: f32) -> f32 {
        self.b0 = 0.997 * self.b0 + white * 0.029_04;
        self.b1 = 0.985 * self.b1 + white * 0.032_57;
        self.b2 = 0.950 * self.b2 + white * 0.048_10;
        (self.b0 + self.b1 + self.b2 + white * 0.1848) * 0.55
    }
}

#[derive(Debug, Clone)]
pub struct VinylCrackleWowDsp {
    sample_rate_hz: f32,
    config: VinylConfig,
    rng: SplitMix64,
    wow_phase: f32,
    flutter_phase: f32,
    delay_l: DelayLine,
    delay_r: DelayLine,
    tone_l: OnePole,
    tone_r: OnePole,
    dc_l: OnePole,
    dc_r: OnePole,
    rumble_lp: OnePole,
    noise_hp_l: OnePole,
    noise_hp_r: OnePole,
    pink_l: PinkState,
    pink_r: PinkState,
    crackle_l: ImpulseVoice,
    crackle_r: ImpulseVoice,
    pop_l: ImpulseVoice,
    pop_r: ImpulseVoice,
    surface_gain: f32,
    rumble_gain: f32,
    crackle_gain: f32,
    pop_gain: f32,
    crackle_prob: f32,
    pop_prob: f32,
    base_delay_samples: f32,
    wow_max_samples: f32,
    flutter_max_samples: f32,
    noise_rms_sq: f32,
    rms_coeff: f32,
    telemetry: VinylTelemetry,
}

impl VinylCrackleWowDsp {
    pub fn new(sample_rate_hz: f32, config: VinylConfig) -> Result<Self, VinylError> {
        validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        let base_delay_samples = (sample_rate_hz * 0.0045).clamp(16.0, 900.0);
        let mut dsp = Self {
            sample_rate_hz,
            config,
            rng: SplitMix64::new(config.seed),
            wow_phase: config.wow_phase_offset,
            flutter_phase: 0.0,
            delay_l: DelayLine::new(),
            delay_r: DelayLine::new(),
            tone_l: OnePole::new(config.hf_rolloff_hz, sample_rate_hz),
            tone_r: OnePole::new(config.hf_rolloff_hz, sample_rate_hz),
            dc_l: OnePole::new(18.0, sample_rate_hz),
            dc_r: OnePole::new(18.0, sample_rate_hz),
            rumble_lp: OnePole::new(48.0, sample_rate_hz),
            noise_hp_l: OnePole::new(180.0, sample_rate_hz),
            noise_hp_r: OnePole::new(180.0, sample_rate_hz),
            pink_l: PinkState::new(),
            pink_r: PinkState::new(),
            crackle_l: ImpulseVoice::new(),
            crackle_r: ImpulseVoice::new(),
            pop_l: ImpulseVoice::new(),
            pop_r: ImpulseVoice::new(),
            surface_gain: 0.0,
            rumble_gain: 0.0,
            crackle_gain: 0.0,
            pop_gain: 0.0,
            crackle_prob: 0.0,
            pop_prob: 0.0,
            base_delay_samples,
            wow_max_samples: (sample_rate_hz * 0.0032).clamp(4.0, 600.0),
            flutter_max_samples: (sample_rate_hz * 0.00055).clamp(1.0, 120.0),
            noise_rms_sq: 0.0,
            rms_coeff: one_pole_coeff(8.0, sample_rate_hz),
            telemetry: VinylTelemetry::default(),
        };
        dsp.refresh_coeffs();
        Ok(dsp)
    }

    fn refresh_coeffs(&mut self) {
        self.tone_l
            .set_cutoff(self.config.hf_rolloff_hz, self.sample_rate_hz);
        self.tone_r
            .set_cutoff(self.config.hf_rolloff_hz, self.sample_rate_hz);
        self.surface_gain = db_to_linear(self.config.surface_noise_db);
        self.rumble_gain = db_to_linear(self.config.rumble_db);
        self.crackle_gain = db_to_linear(self.config.crackle_gain_db);
        self.pop_gain = db_to_linear(self.config.pop_gain_db);
        let crackle_rate_hz = self.config.crackle_density * 28.0;
        let pop_rate_hz = self.config.pop_density * 3.5;
        self.crackle_prob = (crackle_rate_hz / self.sample_rate_hz).clamp(0.0, 0.25);
        self.pop_prob = (pop_rate_hz / self.sample_rate_hz).clamp(0.0, 0.05);
    }

    pub fn set_config(&mut self, config: VinylConfig) -> Result<(), VinylError> {
        config.validate()?;
        self.config = config;
        self.refresh_coeffs();
        Ok(())
    }

    pub fn config(&self) -> &VinylConfig {
        &self.config
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn telemetry(&self) -> VinylTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = VinylTelemetry::default();
        self.noise_rms_sq = 0.0;
    }

    pub fn reset(&mut self) {
        self.rng = SplitMix64::new(self.config.seed);
        self.wow_phase = self.config.wow_phase_offset;
        self.flutter_phase = 0.0;
        self.delay_l.reset();
        self.delay_r.reset();
        self.tone_l.reset();
        self.tone_r.reset();
        self.dc_l.reset();
        self.dc_r.reset();
        self.rumble_lp.reset();
        self.noise_hp_l.reset();
        self.noise_hp_r.reset();
        self.pink_l.reset();
        self.pink_r.reset();
        self.crackle_l.reset();
        self.crackle_r.reset();
        self.pop_l.reset();
        self.pop_r.reset();
        self.reset_telemetry();
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_f32(left, &mut self.telemetry.sanitized_samples);
        let in_r = sanitize_f32(right, &mut self.telemetry.sanitized_samples);

        if self.config.bypass {
            self.update_peaks(in_l, in_r);
            return (in_l, in_r);
        }

        let wow_lfo = 0.78 * sin_turns(self.wow_phase) + 0.22 * sin_turns(self.wow_phase * 2.0);
        let flutter_lfo = sin_turns(self.flutter_phase);
        let mod_offset = wow_lfo * self.config.wow_depth * self.wow_max_samples
            + flutter_lfo * self.config.flutter_depth * self.flutter_max_samples;
        let read_delay = (self.base_delay_samples + mod_offset).clamp(1.0, (DELAY_LEN - 4) as f32);
        self.telemetry.wow_offset_samples = mod_offset;

        self.wow_phase += self.config.speed.hz() / self.sample_rate_hz;
        if self.wow_phase >= 1.0 {
            self.wow_phase -= 1.0;
        }
        self.flutter_phase += self.config.flutter_rate_hz / self.sample_rate_hz;
        if self.flutter_phase >= 1.0 {
            self.flutter_phase -= 1.0;
        }

        self.delay_l.push(in_l);
        self.delay_r.push(in_r);

        let mut wet_l = self.delay_l.read_cubic(read_delay);
        let mut wet_r = self.delay_r.read_cubic(read_delay);

        if self.config.groove_warmth > 0.0 {
            let drive = 1.0 + self.config.groove_warmth * 2.4;
            let norm = 1.0 / fast_tanh(drive).max(0.01);
            let sat_l = fast_tanh(wet_l * drive) * norm;
            let sat_r = fast_tanh(wet_r * drive) * norm;
            let w = self.config.groove_warmth;
            wet_l = wet_l * (1.0 - w) + sat_l * w;
            wet_r = wet_r * (1.0 - w) + sat_r * w;
        }

        wet_l = self.tone_l.process_lp(wet_l);
        wet_r = self.tone_r.process_lp(wet_r);

        let white_l = self.rng.next_bipolar();
        let white_r = self.rng.next_bipolar();
        let hiss_l = self.noise_hp_l.process_hp(self.pink_l.process(white_l)) * self.surface_gain;
        let hiss_r = self.noise_hp_r.process_hp(self.pink_r.process(white_r)) * self.surface_gain;

        let rumble_raw =
            self.rumble_lp.process_lp(self.rng.next_bipolar()) + 0.15 * sin_turns(self.wow_phase);
        let rumble = rumble_raw * self.rumble_gain;

        if self.rng.next_unit() < self.crackle_prob {
            let sign = if self.rng.next_unit() < 0.5 {
                -1.0
            } else {
                1.0
            };
            let amp = (0.35 + 0.65 * self.rng.next_unit()) * self.crackle_gain * sign;
            let decay_ms = 0.25 + 0.9 * self.rng.next_unit();
            let freq_hz = 1800.0 + 4200.0 * self.rng.next_unit();
            if self.rng.next_unit() < 0.5 {
                self.crackle_l
                    .trigger(amp, decay_ms, freq_hz, self.sample_rate_hz);
            } else {
                self.crackle_r
                    .trigger(amp, decay_ms, freq_hz, self.sample_rate_hz);
            }
            self.telemetry.crackle_count = self.telemetry.crackle_count.saturating_add(1);
        }

        if self.rng.next_unit() < self.pop_prob {
            let sign = if self.rng.next_unit() < 0.5 {
                -1.0
            } else {
                1.0
            };
            let amp = (0.45 + 0.55 * self.rng.next_unit()) * self.pop_gain * sign;
            let decay_ms = 1.4 + 3.2 * self.rng.next_unit();
            let freq_hz = 550.0 + 1800.0 * self.rng.next_unit();
            self.pop_l
                .trigger(amp, decay_ms, freq_hz, self.sample_rate_hz);
            self.pop_r.trigger(
                amp * 0.85,
                decay_ms * 1.1,
                freq_hz * 0.92,
                self.sample_rate_hz,
            );
            self.telemetry.pop_count = self.telemetry.pop_count.saturating_add(1);
        }

        let imp_l = self.crackle_l.next_sample() + self.pop_l.next_sample();
        let imp_r = self.crackle_r.next_sample() + self.pop_r.next_sample();

        let n_raw_l = hiss_l + imp_l;
        let n_raw_r = hiss_r + imp_r;
        let n_mid = 0.5 * (n_raw_l + n_raw_r);
        let n_side = 0.5 * (n_raw_l - n_raw_r) * self.config.stereo_width;
        let noise_l = n_mid + n_side + rumble;
        let noise_r = n_mid - n_side + rumble;

        let energy = 0.5 * (noise_l * noise_l + noise_r * noise_r);
        self.noise_rms_sq = self.rms_coeff * self.noise_rms_sq + (1.0 - self.rms_coeff) * energy;
        self.telemetry.noise_rms = fast_sqrt(self.noise_rms_sq);

        wet_l = self.dc_l.process_hp(wet_l + noise_l);
        wet_r = self.dc_r.process_hp(wet_r + noise_r);

        let mix = self.config.dry_wet;
        let out_l = sanitize_f32(
            in_l * (1.0 - mix) + wet_l * mix,
            &mut self.telemetry.sanitized_samples,
        );
        let out_r = sanitize_f32(
            in_r * (1.0 - mix) + wet_r * mix,
            &mut self.telemetry.sanitized_samples,
        );

        self.update_peaks(out_l, out_r);
        (out_l, out_r)
    }

    fn update_peaks(&mut self, left: f32, right: f32) {
        let al = left.abs();
        let ar = right.abs();
        if al > self.telemetry.peak_left {
            self.telemetry.peak_left = al;
        }
        if ar > self.telemetry.peak_right {
            self.telemetry.peak_right = ar;
        }
    }

    pub fn process_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), VinylError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(VinylError::InvalidBufferLength);
        }
        for i in 0..len {
            let (l, r) = self.process_sample(in_left[i], in_right[i]);
            out_left[i] = l;
            out_right[i] = r;
        }
        Ok(())
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), VinylError> {
        if left.len() != right.len() {
            return Err(VinylError::InvalidBufferLength);
        }
        for i in 0..left.len() {
            let (l, r) = self.process_sample(left[i], right[i]);
            left[i] = l;
            right[i] = r;
        }
        Ok(())
    }
}
