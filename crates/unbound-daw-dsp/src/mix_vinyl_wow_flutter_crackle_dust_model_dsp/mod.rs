#![cfg_attr(not(test), no_std)]

use core::f32::consts::PI;
use core::fmt;

const TWO_PI: f32 = 2.0 * PI;
const MIN_SAMPLE_RATE: f32 = 8000.0;
const MAX_SAMPLE_RATE: f32 = 384000.0;
const DELAY_LEN: usize = 2048;
const DELAY_MASK: usize = DELAY_LEN - 1;
const DUST_VOICES: usize = 8;
const MAX_WOW_DEPTH_PCT: f32 = 2.0;
const MAX_FLUTTER_DEPTH_PCT: f32 = 1.0;
const MAX_WOW_DRIFT_HZ: f32 = 2.5;
const MIN_WOW_DRIFT_HZ: f32 = 0.05;
const MIN_FLUTTER_RATE_HZ: f32 = 4.0;
const MAX_FLUTTER_RATE_HZ: f32 = 28.0;
const MAX_DUST_RATE_PER_SEC: f32 = 40.0;
const MAX_POP_RATE_PER_MIN: f32 = 60.0;
const OUTPUT_LIMIT: f32 = 4.0;
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VinylError {
    InvalidSampleRate,
    InvalidParameter(&'static str),
    BufferLengthMismatch,
}

impl VinylError {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 8000 Hz 至 384000 Hz 范围内",
            Self::InvalidParameter(msg) => msg,
            Self::BufferLengthMismatch => "左右声道缓冲区长度必须一致",
        }
    }
}

impl fmt::Display for VinylError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum VinylSpeed {
    #[default]
    Rpm33,
    Rpm45,
    Rpm78,
}

impl VinylSpeed {
    #[must_use]
    pub fn rotation_hz(self) -> f32 {
        match self {
            Self::Rpm33 => 33.333_332 / 60.0,
            Self::Rpm45 => 45.0 / 60.0,
            Self::Rpm78 => 78.0 / 60.0,
        }
    }

    #[must_use]
    pub fn rpm_value(self) -> f32 {
        match self {
            Self::Rpm33 => 33.333_332,
            Self::Rpm45 => 45.0,
            Self::Rpm78 => 78.0,
        }
    }

    #[must_use]
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Rpm33 => "33⅓ 转/分（密纹长唱片）",
            Self::Rpm45 => "45 转/分（单曲唱片）",
            Self::Rpm78 => "78 转/分（复古粗纹唱片）",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum VinylNoisePreset {
    Mint,
    #[default]
    NearMint,
    LightWear,
    VintageCrate,
    HeavyStatic,
}

impl VinylNoisePreset {
    #[must_use]
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mint => "全新压盘",
            Self::NearMint => "近乎全新",
            Self::LightWear => "轻微磨损",
            Self::VintageCrate => "复古旧藏",
            Self::HeavyStatic => "重度静电灰尘",
        }
    }

    #[must_use]
    pub fn to_config(self, seed: u64) -> VinylConfig {
        let mut cfg = VinylConfig {
            seed,
            ..VinylConfig::default()
        };
        match self {
            Self::Mint => {
                cfg.wow_depth_pct = 0.04;
                cfg.flutter_depth_pct = 0.02;
                cfg.crackle_density = 0.05;
                cfg.crackle_gain_db = -58.0;
                cfg.dust_rate_per_sec = 0.35;
                cfg.dust_gain_db = -48.0;
                cfg.pop_rate_per_min = 0.5;
                cfg.rumble_gain_db = -62.0;
                cfg.hiss_gain_db = -68.0;
                cfg.warp_amount = 0.05;
            }
            Self::NearMint => {}
            Self::LightWear => {
                cfg.wow_depth_pct = 0.14;
                cfg.flutter_depth_pct = 0.07;
                cfg.crackle_density = 0.28;
                cfg.crackle_gain_db = -42.0;
                cfg.dust_rate_per_sec = 3.2;
                cfg.dust_gain_db = -32.0;
                cfg.pop_rate_per_min = 4.0;
                cfg.rumble_gain_db = -50.0;
                cfg.hiss_gain_db = -54.0;
                cfg.warp_amount = 0.18;
            }
            Self::VintageCrate => {
                cfg.wow_depth_pct = 0.32;
                cfg.flutter_depth_pct = 0.15;
                cfg.crackle_density = 0.58;
                cfg.crackle_gain_db = -32.0;
                cfg.dust_rate_per_sec = 9.5;
                cfg.dust_gain_db = -22.0;
                cfg.pop_rate_per_min = 14.0;
                cfg.rumble_gain_db = -42.0;
                cfg.hiss_gain_db = -45.0;
                cfg.warp_amount = 0.35;
                cfg.tone_tilt = -0.22;
            }
            Self::HeavyStatic => {
                cfg.wow_depth_pct = 0.55;
                cfg.flutter_depth_pct = 0.26;
                cfg.crackle_density = 0.85;
                cfg.crackle_gain_db = -24.0;
                cfg.dust_rate_per_sec = 22.0;
                cfg.dust_gain_db = -14.0;
                cfg.pop_rate_per_min = 28.0;
                cfg.rumble_gain_db = -36.0;
                cfg.hiss_gain_db = -38.0;
                cfg.warp_amount = 0.55;
                cfg.tone_tilt = 0.25;
            }
        }
        cfg
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VinylConfig {
    pub speed: VinylSpeed,
    pub wow_depth_pct: f32,
    pub wow_drift_hz: f32,
    pub flutter_depth_pct: f32,
    pub flutter_rate_hz: f32,
    pub crackle_density: f32,
    pub crackle_gain_db: f32,
    pub dust_rate_per_sec: f32,
    pub dust_gain_db: f32,
    pub pop_rate_per_min: f32,
    pub rumble_gain_db: f32,
    pub hiss_gain_db: f32,
    pub stereo_width: f32,
    pub warp_amount: f32,
    pub tone_tilt: f32,
    pub dry_wet: f32,
    pub seed: u64,
}

impl Default for VinylConfig {
    fn default() -> Self {
        Self {
            speed: VinylSpeed::Rpm33,
            wow_depth_pct: 0.08,
            wow_drift_hz: 0.555_555_6,
            flutter_depth_pct: 0.04,
            flutter_rate_hz: 11.5,
            crackle_density: 0.14,
            crackle_gain_db: -48.0,
            dust_rate_per_sec: 1.5,
            dust_gain_db: -38.0,
            pop_rate_per_min: 1.5,
            rumble_gain_db: -56.0,
            hiss_gain_db: -60.0,
            stereo_width: 0.72,
            warp_amount: 0.1,
            tone_tilt: 0.0,
            dry_wet: 1.0,
            seed: 0x5649_4e59_4c33_3833,
        }
    }
}

impl VinylConfig {
    pub fn validate(&self) -> Result<(), VinylError> {
        check_range(
            self.wow_depth_pct,
            0.0,
            MAX_WOW_DEPTH_PCT,
            "慢速抖晃深度必须在 0% 至 2% 范围内",
        )?;
        check_range(
            self.wow_drift_hz,
            MIN_WOW_DRIFT_HZ,
            MAX_WOW_DRIFT_HZ,
            "慢速抖晃频率必须在 0.05 Hz 至 2.5 Hz 范围内",
        )?;
        check_range(
            self.flutter_depth_pct,
            0.0,
            MAX_FLUTTER_DEPTH_PCT,
            "快速颤振深度必须在 0% 至 1% 范围内",
        )?;
        check_range(
            self.flutter_rate_hz,
            MIN_FLUTTER_RATE_HZ,
            MAX_FLUTTER_RATE_HZ,
            "快速颤振频率必须在 4 Hz 至 28 Hz 范围内",
        )?;
        check_range(
            self.crackle_density,
            0.0,
            1.0,
            "爆裂颗粒密度必须在 0.0 至 1.0 范围内",
        )?;
        check_range(
            self.crackle_gain_db,
            -80.0,
            0.0,
            "爆裂声增益必须在 -80 dB 至 0 dB 范围内",
        )?;
        check_range(
            self.dust_rate_per_sec,
            0.0,
            MAX_DUST_RATE_PER_SEC,
            "灰尘脉冲速率必须在 0 至 40 次/秒 范围内",
        )?;
        check_range(
            self.dust_gain_db,
            -80.0,
            0.0,
            "灰尘脉冲增益必须在 -80 dB 至 0 dB 范围内",
        )?;
        check_range(
            self.pop_rate_per_min,
            0.0,
            MAX_POP_RATE_PER_MIN,
            "深划痕爆音速率必须在 0 至 60 次/分钟 范围内",
        )?;
        check_range(
            self.rumble_gain_db,
            -80.0,
            -12.0,
            "转盘低频隆隆声增益必须在 -80 dB 至 -12 dB 范围内",
        )?;
        check_range(
            self.hiss_gain_db,
            -90.0,
            -20.0,
            "沟槽底噪增益必须在 -90 dB 至 -20 dB 范围内",
        )?;
        check_range(
            self.stereo_width,
            0.0,
            1.0,
            "立体声噪声宽度必须在 0.0 至 1.0 范围内",
        )?;
        check_range(
            self.warp_amount,
            0.0,
            1.0,
            "碟片翘曲调制量必须在 0.0 至 1.0 范围内",
        )?;
        check_range(
            self.tone_tilt,
            -1.0,
            1.0,
            "表面噪声频谱倾斜必须在 -1.0 至 1.0 范围内",
        )?;
        check_range(self.dry_wet, 0.0, 1.0, "干湿比必须在 0.0 至 1.0 范围内")?;
        Ok(())
    }

    #[must_use]
    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut h = FNV_OFFSET;
        h = fnv_u32(h, self.speed as u32);
        h = fnv_f32(h, self.wow_depth_pct);
        h = fnv_f32(h, self.wow_drift_hz);
        h = fnv_f32(h, self.flutter_depth_pct);
        h = fnv_f32(h, self.flutter_rate_hz);
        h = fnv_f32(h, self.crackle_density);
        h = fnv_f32(h, self.crackle_gain_db);
        h = fnv_f32(h, self.dust_rate_per_sec);
        h = fnv_f32(h, self.dust_gain_db);
        h = fnv_f32(h, self.pop_rate_per_min);
        h = fnv_f32(h, self.rumble_gain_db);
        h = fnv_f32(h, self.hiss_gain_db);
        h = fnv_f32(h, self.stereo_width);
        h = fnv_f32(h, self.warp_amount);
        h = fnv_f32(h, self.tone_tilt);
        h = fnv_f32(h, self.dry_wet);
        h = fnv_u64(h, self.seed);
        h
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VinylTelemetry {
    pub wow_offset_samples: f32,
    pub flutter_offset_samples: f32,
    pub total_delay_samples: f32,
    pub inst_pitch_cents: f32,
    pub dust_events_total: u64,
    pub pop_events_total: u64,
    pub crackle_energy_rms: f32,
    pub rumble_energy_rms: f32,
    pub peak_output_lin: f32,
    pub rotation_phase: f32,
}

#[derive(Clone, Copy, Debug)]
struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(seed: u64) -> Self {
        let safe = if seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            seed
        };
        Self { state: safe }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = if x == 0 { 0x9e37_79b9_7f4a_7c15 } else { x };
        self.state
    }

    fn next_unit(&mut self) -> f32 {
        let bits = (self.next_u64() >> 40) as u32;
        (bits as f32) * (1.0 / 16_777_216.0)
    }

    fn next_bipolar(&mut self) -> f32 {
        self.next_unit() * 2.0 - 1.0
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct OnePoleLp {
    z: f32,
    a: f32,
}

impl OnePoleLp {
    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate: f32) {
        let fc = cutoff_hz.clamp(1.0, sample_rate * 0.45);
        self.a = (1.0 - exp_approx(-TWO_PI * fc / sample_rate)).clamp(0.0, 1.0);
    }

    fn reset(&mut self) {
        self.z = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        self.z += self.a * (x - self.z);
        self.z
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct OnePoleHp {
    prev_x: f32,
    prev_y: f32,
    r: f32,
}

impl OnePoleHp {
    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate: f32) {
        let fc = cutoff_hz.clamp(1.0, sample_rate * 0.45);
        self.r = exp_approx(-TWO_PI * fc / sample_rate).clamp(0.0, 0.9999);
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = x - self.prev_x + self.r * self.prev_y;
        self.prev_x = x;
        self.prev_y = y;
        y
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct BiquadBandpass {
    b0: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadBandpass {
    fn set_params(&mut self, freq_hz: f32, q: f32, sample_rate: f32) {
        let fc = freq_hz.clamp(10.0, sample_rate * 0.45);
        let safe_q = q.clamp(0.25, 16.0);
        let w0 = TWO_PI * fc / sample_rate;
        let cos_w0 = cos_rad(w0);
        let sin_w0 = sin_rad(w0);
        let alpha = sin_w0 / (2.0 * safe_q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = alpha * inv_a0;
        self.b2 = -alpha * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = -self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[derive(Clone, Copy, Debug)]
struct FractionalDelayLine {
    buf: [f32; DELAY_LEN],
    write_idx: usize,
}

impl FractionalDelayLine {
    fn new() -> Self {
        Self {
            buf: [0.0; DELAY_LEN],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        for slot in &mut self.buf {
            *slot = 0.0;
        }
        self.write_idx = 0;
    }

    fn push(&mut self, x: f32) {
        self.buf[self.write_idx] = sanitize_sample(x);
        self.write_idx = (self.write_idx + 1) & DELAY_MASK;
    }

    fn read_hermite(&self, delay_samples: f32) -> f32 {
        let clamped = delay_samples.clamp(2.0, (DELAY_LEN - 4) as f32);
        let int_part = clamped as usize;
        let frac = clamped - (int_part as f32);
        let base = self.write_idx.wrapping_sub(int_part + 1);
        let ym1 = self.buf[base.wrapping_add(1) & DELAY_MASK];
        let y0 = self.buf[base & DELAY_MASK];
        let y1 = self.buf[base.wrapping_sub(1) & DELAY_MASK];
        let y2 = self.buf[base.wrapping_sub(2) & DELAY_MASK];
        let c0 = y0;
        let c1 = 0.5 * (y1 - ym1);
        let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
        let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct DustVoice {
    active: bool,
    amp: f32,
    env: f32,
    decay: f32,
    phase: f32,
    phase_inc: f32,
    sharpness: f32,
    samples_left: u32,
}

impl DustVoice {
    fn trigger(&mut self, amp: f32, freq_hz: f32, decay_ms: f32, sharpness: f32, sample_rate: f32) {
        let safe_ms = decay_ms.clamp(0.15, 25.0);
        let decay_samples = (safe_ms * 0.001 * sample_rate).clamp(2.0, sample_rate * 0.05);
        self.active = true;
        self.amp = amp.clamp(-2.0, 2.0);
        self.env = 1.0;
        self.decay = exp_approx(-5.0 / decay_samples).clamp(0.5, 0.9999);
        self.phase = 0.0;
        self.phase_inc = TWO_PI * freq_hz.clamp(250.0, sample_rate * 0.42) / sample_rate;
        self.sharpness = sharpness.clamp(0.1, 1.0);
        self.samples_left = (decay_samples as u32).saturating_add(1);
    }

    fn process(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let body = sin_rad(self.phase);
        let tick = if self.samples_left > 0 && self.env > 0.85 {
            1.0
        } else {
            0.0
        };
        let out =
            self.amp * self.env * (self.sharpness * tick + (1.0 - self.sharpness * 0.45) * body);
        self.phase = wrap_phase(self.phase + self.phase_inc);
        self.env *= self.decay;
        if self.samples_left > 0 {
            self.samples_left -= 1;
        }
        if self.samples_left == 0 || self.env < 1.0e-4 {
            self.active = false;
            self.env = 0.0;
        }
        out
    }
}

#[derive(Clone, Copy, Debug)]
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
        self.b0 = 0.997 * self.b0 + white * 0.029_046;
        self.b1 = 0.985 * self.b1 + white * 0.032_578;
        self.b2 = 0.950 * self.b2 + white * 0.048_093;
        (self.b0 + self.b1 + self.b2 + white * 0.1848) * 1.4
    }
}

#[derive(Clone, Debug)]
pub struct VinylWowFlutterCrackleDustDsp {
    sample_rate: f32,
    config: VinylConfig,
    delay_l: FractionalDelayLine,
    delay_r: FractionalDelayLine,
    rng_l: XorShift64,
    rng_r: XorShift64,
    rotation_phase: f32,
    wow_phase: f32,
    flutter_phase: f32,
    flutter_sub_phase: f32,
    rumble_bp: BiquadBandpass,
    rumble_lp: OnePoleLp,
    hiss_pink_l: PinkState,
    hiss_pink_r: PinkState,
    crackle_bp_l: BiquadBandpass,
    crackle_bp_r: BiquadBandpass,
    noise_tilt_lp_l: OnePoleLp,
    noise_tilt_lp_r: OnePoleLp,
    noise_hp_l: OnePoleHp,
    noise_hp_r: OnePoleHp,
    voices_l: [DustVoice; DUST_VOICES],
    voices_r: [DustVoice; DUST_VOICES],
    base_delay_samples: f32,
    max_mod_samples: f32,
    crackle_rms_acc: f32,
    rumble_rms_acc: f32,
    telemetry: VinylTelemetry,
}

impl VinylWowFlutterCrackleDustDsp {
    pub fn new(sample_rate: f32, config: VinylConfig) -> Result<Self, VinylError> {
        validate_sample_rate(sample_rate)?;
        config.validate()?;
        let mut engine = Self {
            sample_rate,
            config,
            delay_l: FractionalDelayLine::new(),
            delay_r: FractionalDelayLine::new(),
            rng_l: XorShift64::new(config.seed),
            rng_r: XorShift64::new(config.seed ^ 0x6a09_e667_f3bc_c909),
            rotation_phase: 0.0,
            wow_phase: 0.0,
            flutter_phase: 0.0,
            flutter_sub_phase: 0.0,
            rumble_bp: BiquadBandpass::default(),
            rumble_lp: OnePoleLp::default(),
            hiss_pink_l: PinkState::new(),
            hiss_pink_r: PinkState::new(),
            crackle_bp_l: BiquadBandpass::default(),
            crackle_bp_r: BiquadBandpass::default(),
            noise_tilt_lp_l: OnePoleLp::default(),
            noise_tilt_lp_r: OnePoleLp::default(),
            noise_hp_l: OnePoleHp::default(),
            noise_hp_r: OnePoleHp::default(),
            voices_l: [DustVoice::default(); DUST_VOICES],
            voices_r: [DustVoice::default(); DUST_VOICES],
            base_delay_samples: 0.0,
            max_mod_samples: 0.0,
            crackle_rms_acc: 0.0,
            rumble_rms_acc: 0.0,
            telemetry: VinylTelemetry::default(),
        };
        engine.recompute_derived();
        Ok(engine)
    }

    pub fn with_preset(
        sample_rate: f32,
        preset: VinylNoisePreset,
        seed: u64,
    ) -> Result<Self, VinylError> {
        Self::new(sample_rate, preset.to_config(seed))
    }

    pub fn reset(&mut self) {
        self.delay_l.reset();
        self.delay_r.reset();
        self.rng_l = XorShift64::new(self.config.seed);
        self.rng_r = XorShift64::new(self.config.seed ^ 0x6a09_e667_f3bc_c909);
        self.rotation_phase = 0.0;
        self.wow_phase = 0.0;
        self.flutter_phase = 0.0;
        self.flutter_sub_phase = 0.0;
        self.rumble_bp.reset();
        self.rumble_lp.reset();
        self.hiss_pink_l.reset();
        self.hiss_pink_r.reset();
        self.crackle_bp_l.reset();
        self.crackle_bp_r.reset();
        self.noise_tilt_lp_l.reset();
        self.noise_tilt_lp_r.reset();
        self.noise_hp_l.reset();
        self.noise_hp_r.reset();
        for voice in &mut self.voices_l {
            *voice = DustVoice::default();
        }
        for voice in &mut self.voices_r {
            *voice = DustVoice::default();
        }
        self.crackle_rms_acc = 0.0;
        self.rumble_rms_acc = 0.0;
        self.telemetry = VinylTelemetry::default();
    }

    pub fn set_config(&mut self, config: VinylConfig) -> Result<(), VinylError> {
        config.validate()?;
        self.config = config;
        self.recompute_derived();
        Ok(())
    }

    #[must_use]
    pub fn config(&self) -> VinylConfig {
        self.config
    }

    #[must_use]
    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    #[must_use]
    pub fn telemetry(&self) -> VinylTelemetry {
        self.telemetry
    }

    #[must_use]
    pub fn compute_config_fingerprint(&self) -> u64 {
        self.config.fingerprint_fnv1a64()
    }

    fn recompute_derived(&mut self) {
        let target_base = self.sample_rate * 0.012;
        let max_safe = (DELAY_LEN as f32) * 0.45;
        self.base_delay_samples = target_base.clamp(64.0, max_safe);
        self.max_mod_samples = (self.base_delay_samples - 8.0).clamp(4.0, max_safe);

        let rumble_hz = (self.config.speed.rotation_hz() * 38.0).clamp(18.0, 52.0);
        self.rumble_bp.set_params(rumble_hz, 2.2, self.sample_rate);
        self.rumble_lp.set_cutoff(140.0, self.sample_rate);

        let crackle_fc = (3400.0 + self.config.tone_tilt * 1800.0).clamp(1400.0, 7500.0);
        self.crackle_bp_l
            .set_params(crackle_fc, 1.4, self.sample_rate);
        self.crackle_bp_r
            .set_params(crackle_fc * 1.07, 1.4, self.sample_rate);

        let tilt_fc = (6500.0 + self.config.tone_tilt * 4500.0).clamp(1800.0, 14000.0);
        self.noise_tilt_lp_l.set_cutoff(tilt_fc, self.sample_rate);
        self.noise_tilt_lp_r.set_cutoff(tilt_fc, self.sample_rate);
        self.noise_hp_l.set_cutoff(180.0, self.sample_rate);
        self.noise_hp_r.set_cutoff(180.0, self.sample_rate);
    }

    #[must_use]
    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);

        self.delay_l.push(in_l);
        self.delay_r.push(in_r);

        let rot_hz = self.config.speed.rotation_hz();
        let wow_hz = self.config.wow_drift_hz;
        let flutter_hz = self.config.flutter_rate_hz;

        let rot_sin = sin_rad(self.rotation_phase);
        let wow_lfo = 0.72 * sin_rad(self.wow_phase) + 0.28 * rot_sin;
        let flutter_lfo =
            0.78 * sin_rad(self.flutter_phase) + 0.22 * sin_rad(self.flutter_sub_phase);

        let wow_depth_samples = (self.config.wow_depth_pct * 0.01)
            * (self.sample_rate / (TWO_PI * wow_hz.max(0.05)))
            * 0.12;
        let flutter_depth_samples = (self.config.flutter_depth_pct * 0.01)
            * (self.sample_rate / (TWO_PI * flutter_hz.max(1.0)))
            * 0.45;

        let wow_offset = (wow_lfo * wow_depth_samples)
            .clamp(-self.max_mod_samples * 0.75, self.max_mod_samples * 0.75);
        let flutter_offset = (flutter_lfo * flutter_depth_samples)
            .clamp(-self.max_mod_samples * 0.25, self.max_mod_samples * 0.25);
        let total_delay = (self.base_delay_samples + wow_offset + flutter_offset)
            .clamp(2.0, (DELAY_LEN - 4) as f32);

        let delayed_l = self.delay_l.read_hermite(total_delay);
        let delayed_r = self.delay_r.read_hermite(total_delay);

        let warp_gain = 1.0 - self.config.warp_amount * 0.09 * (0.5 + 0.5 * rot_sin);
        let (noise_l, noise_r) = self.generate_surface_noise(rot_sin);

        let wet_l = delayed_l * warp_gain + noise_l;
        let wet_r = delayed_r * warp_gain + noise_r;

        let dw = self.config.dry_wet;
        let out_l = clamp_output(in_l * (1.0 - dw) + wet_l * dw);
        let out_r = clamp_output(in_r * (1.0 - dw) + wet_r * dw);

        let wow_deriv = (self.config.wow_depth_pct * 0.01) * cos_rad(self.wow_phase);
        let flutter_deriv = (self.config.flutter_depth_pct * 0.01) * cos_rad(self.flutter_phase);
        let inst_pitch_cents = (wow_deriv + flutter_deriv) * 1200.0 * 1.442_695;

        self.rotation_phase = wrap_phase(self.rotation_phase + TWO_PI * rot_hz / self.sample_rate);
        self.wow_phase = wrap_phase(self.wow_phase + TWO_PI * wow_hz / self.sample_rate);
        self.flutter_phase =
            wrap_phase(self.flutter_phase + TWO_PI * flutter_hz / self.sample_rate);
        self.flutter_sub_phase =
            wrap_phase(self.flutter_sub_phase + TWO_PI * (flutter_hz * 1.73) / self.sample_rate);

        let peak = abs_f32(out_l).max(abs_f32(out_r));
        self.telemetry.wow_offset_samples = wow_offset;
        self.telemetry.flutter_offset_samples = flutter_offset;
        self.telemetry.total_delay_samples = total_delay;
        self.telemetry.inst_pitch_cents = inst_pitch_cents;
        self.telemetry.peak_output_lin = self.telemetry.peak_output_lin.max(peak);
        self.telemetry.rotation_phase = self.rotation_phase;

        (out_l, out_r)
    }

    #[must_use]
    pub fn process_noise_only_stereo(&mut self) -> (f32, f32) {
        let rot_hz = self.config.speed.rotation_hz();
        let rot_sin = sin_rad(self.rotation_phase);
        let (nl, nr) = self.generate_surface_noise(rot_sin);
        self.rotation_phase = wrap_phase(self.rotation_phase + TWO_PI * rot_hz / self.sample_rate);
        self.telemetry.rotation_phase = self.rotation_phase;
        let peak = abs_f32(nl).max(abs_f32(nr));
        self.telemetry.peak_output_lin = self.telemetry.peak_output_lin.max(peak);
        (clamp_output(nl), clamp_output(nr))
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), VinylError> {
        if left.len() != right.len() {
            return Err(VinylError::BufferLengthMismatch);
        }
        for i in 0..left.len() {
            let (ol, or) = self.process_sample_stereo(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
        }
        Ok(())
    }

    pub fn process_mono_in_place(&mut self, samples: &mut [f32]) {
        for slot in samples {
            let (ol, or) = self.process_sample_stereo(*slot, *slot);
            *slot = 0.5 * (ol + or);
        }
    }

    fn generate_surface_noise(&mut self, rot_sin: f32) -> (f32, f32) {
        let white_l = self.rng_l.next_bipolar();
        let white_r = self.rng_r.next_bipolar();

        let rumble_gain = db_to_lin(self.config.rumble_gain_db);
        let rumble_raw = 0.5 * (white_l + white_r);
        let rumble_sig =
            self.rumble_lp.process(self.rumble_bp.process(rumble_raw)) * rumble_gain * 3.5;

        let hiss_gain = db_to_lin(self.config.hiss_gain_db);
        let hiss_l = self.hiss_pink_l.process(white_l) * hiss_gain;
        let hiss_r = self.hiss_pink_r.process(white_r) * hiss_gain;

        let crackle_gain = db_to_lin(self.config.crackle_gain_db);
        let thresh = 1.0 - (self.config.crackle_density * 0.045).clamp(0.0, 0.06);
        let c_raw_l = if self.rng_l.next_unit() > thresh {
            let s = self.rng_l.next_bipolar();
            s * s * s
        } else {
            0.0
        };
        let c_raw_r = if self.rng_r.next_unit() > thresh {
            let s = self.rng_r.next_bipolar();
            s * s * s
        } else {
            0.0
        };
        let crackle_l = self.crackle_bp_l.process(c_raw_l) * crackle_gain * 5.0;
        let crackle_r = self.crackle_bp_r.process(c_raw_r) * crackle_gain * 5.0;

        let dust_gain = db_to_lin(self.config.dust_gain_db);
        let warp_density_boost = 1.0 + self.config.warp_amount * 0.35 * (0.5 + 0.5 * rot_sin);
        let dust_prob = (self.config.dust_rate_per_sec * warp_density_boost / self.sample_rate)
            .clamp(0.0, 0.25);
        let pop_prob = (self.config.pop_rate_per_min / (60.0 * self.sample_rate)).clamp(0.0, 0.05);

        if self.rng_l.next_unit() < dust_prob {
            let amp = self.rng_l.next_bipolar() * (0.35 + 0.65 * self.rng_l.next_unit());
            let freq = 1400.0 + self.rng_l.next_unit() * 3400.0;
            let decay_ms = 0.25 + self.rng_l.next_unit() * 1.4;
            spawn_voice(
                &mut self.voices_l,
                amp,
                freq,
                decay_ms,
                0.72,
                self.sample_rate,
            );
            self.telemetry.dust_events_total = self.telemetry.dust_events_total.saturating_add(1);
        }
        if self.rng_r.next_unit() < dust_prob {
            let amp = self.rng_r.next_bipolar() * (0.35 + 0.65 * self.rng_r.next_unit());
            let freq = 1400.0 + self.rng_r.next_unit() * 3400.0;
            let decay_ms = 0.25 + self.rng_r.next_unit() * 1.4;
            spawn_voice(
                &mut self.voices_r,
                amp,
                freq,
                decay_ms,
                0.72,
                self.sample_rate,
            );
            self.telemetry.dust_events_total = self.telemetry.dust_events_total.saturating_add(1);
        }

        if self.rng_l.next_unit() < pop_prob {
            let sign = if self.rng_l.next_unit() < 0.5 {
                -1.0
            } else {
                1.0
            };
            let amp = sign * (0.85 + 0.55 * self.rng_l.next_unit());
            let freq = 420.0 + self.rng_l.next_unit() * 980.0;
            let decay_ms = 2.8 + self.rng_l.next_unit() * 6.5;
            spawn_voice(
                &mut self.voices_l,
                amp,
                freq,
                decay_ms,
                0.92,
                self.sample_rate,
            );
            spawn_voice(
                &mut self.voices_r,
                amp * (0.35 + 0.35 * (1.0 - self.config.stereo_width)),
                freq * 1.05,
                decay_ms * 0.9,
                0.88,
                self.sample_rate,
            );
            self.telemetry.pop_events_total = self.telemetry.pop_events_total.saturating_add(1);
        }

        let mut dust_l = 0.0;
        let mut dust_r = 0.0;
        for voice in &mut self.voices_l {
            dust_l += voice.process();
        }
        for voice in &mut self.voices_r {
            dust_r += voice.process();
        }
        dust_l *= dust_gain;
        dust_r *= dust_gain;

        let raw_top_l = self
            .noise_hp_l
            .process(self.noise_tilt_lp_l.process(hiss_l + crackle_l + dust_l));
        let raw_top_r = self
            .noise_hp_r
            .process(self.noise_tilt_lp_r.process(hiss_r + crackle_r + dust_r));

        let mid = 0.5 * (raw_top_l + raw_top_r);
        let side = 0.5 * (raw_top_l - raw_top_r) * self.config.stereo_width;
        let final_l = mid + side + rumble_sig;
        let final_r = mid - side + rumble_sig;

        let crackle_sq = 0.5 * (crackle_l * crackle_l + crackle_r * crackle_r);
        self.crackle_rms_acc += 0.002 * (crackle_sq - self.crackle_rms_acc);
        let rumble_sq = rumble_sig * rumble_sig;
        self.rumble_rms_acc += 0.002 * (rumble_sq - self.rumble_rms_acc);
        self.telemetry.crackle_energy_rms = sqrt_approx(self.crackle_rms_acc.max(0.0));
        self.telemetry.rumble_energy_rms = sqrt_approx(self.rumble_rms_acc.max(0.0));

        (final_l, final_r)
    }
}

fn spawn_voice(
    pool: &mut [DustVoice; DUST_VOICES],
    amp: f32,
    freq_hz: f32,
    decay_ms: f32,
    sharpness: f32,
    sample_rate: f32,
) {
    let mut weakest_idx = 0usize;
    let mut weakest_env = 10.0f32;
    for (idx, voice) in pool.iter().enumerate() {
        if !voice.active {
            pool[idx].trigger(amp, freq_hz, decay_ms, sharpness, sample_rate);
            return;
        }
        if voice.env < weakest_env {
            weakest_env = voice.env;
            weakest_idx = idx;
        }
    }
    pool[weakest_idx].trigger(amp, freq_hz, decay_ms, sharpness, sample_rate);
}

fn validate_sample_rate(sample_rate: f32) -> Result<(), VinylError> {
    if !sample_rate.is_finite() || sample_rate < MIN_SAMPLE_RATE || sample_rate > MAX_SAMPLE_RATE {
        return Err(VinylError::InvalidSampleRate);
    }
    Ok(())
}

fn check_range(val: f32, min_v: f32, max_v: f32, err_msg: &'static str) -> Result<(), VinylError> {
    if !val.is_finite() || val < min_v || val > max_v {
        return Err(VinylError::InvalidParameter(err_msg));
    }
    Ok(())
}

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(-OUTPUT_LIMIT, OUTPUT_LIMIT)
    } else {
        0.0
    }
}

fn clamp_output(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(-OUTPUT_LIMIT, OUTPUT_LIMIT)
    } else {
        0.0
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn wrap_phase(mut phase: f32) -> f32 {
    while phase >= TWO_PI {
        phase -= TWO_PI;
    }
    while phase < 0.0 {
        phase += TWO_PI;
    }
    phase
}

fn sin_rad(x: f32) -> f32 {
    let mut p = wrap_phase(x);
    if p > PI {
        p -= TWO_PI;
    }
    let b = 4.0 / PI;
    let c = -4.0 / (PI * PI);
    let y = b * p + c * p * abs_f32(p);
    0.225 * (y * abs_f32(y) - y) + y
}

fn cos_rad(x: f32) -> f32 {
    sin_rad(x + 0.5 * PI)
}

fn exp_approx(x: f32) -> f32 {
    let cx = x.clamp(-20.0, 20.0);
    let scaled = cx * 0.0625;
    let mut p = 1.0 + scaled + scaled * scaled * 0.5 + scaled * scaled * scaled * (1.0 / 6.0);
    p *= p;
    p *= p;
    p *= p;
    p *= p;
    p
}

fn sqrt_approx(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    for _ in 0..8 {
        guess = 0.5 * (guess + x / guess);
    }
    guess
}

fn db_to_lin(db: f32) -> f32 {
    if db <= -90.0 {
        return 0.0;
    }
    exp_approx(db * 0.115_129_255)
}

fn fnv_u64(mut hash: u64, value: u64) -> u64 {
    for shift in [0u32, 8, 16, 24, 32, 40, 48, 56] {
        hash ^= (value >> shift) & 0xff;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_u32(hash: u64, value: u32) -> u64 {
    fnv_u64(hash, u64::from(value))
}

fn fnv_f32(hash: u64, value: f32) -> u64 {
    let bits = if value == 0.0 { 0u32 } else { value.to_bits() };
    fnv_u32(hash, bits)
}

#[cfg(test)]
mod tests;
