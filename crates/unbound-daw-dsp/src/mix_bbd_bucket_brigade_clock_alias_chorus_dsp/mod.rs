#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_BBD_STAGES: usize = 4096;
const MIN_BBD_STAGES: usize = 64;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_CLOCK_HZ: f64 = 1000.0;
const MAX_CLOCK_HZ: f64 = 250000.0;
const MIN_LFO_RATE_HZ: f64 = 0.02;
const MAX_LFO_RATE_HZ: f64 = 12.0;
const MAX_FEEDBACK: f64 = 0.95;
const MIN_CUTOFF_HZ: f64 = 500.0;
const MAX_CUTOFF_HZ: f64 = 24000.0;
const MAX_NOISE_FLOOR: f64 = 0.05;
const MAX_STEREO_PHASE_DEG: f64 = 180.0;
const TWO_PI: f64 = 6.283185307179586;
const PI: f64 = 3.141592653589793;
const HALF_PI: f64 = 1.5707963267948966;
const INV_TWO_PI: f64 = 0.15915494309189535;
const BUTTERWORTH_Q_STAGE1: f64 = 0.541196100146197;
const BUTTERWORTH_Q_STAGE2: f64 = 1.3065629648763766;
const LFSR_SEED_LEFT: u32 = 0x9E37_79B9;
const LFSR_SEED_RIGHT: u32 = 0x517C_C1B7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BbdChorusError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidClockRange,
    InvalidLfoRate,
    InvalidLfoDepth,
    InvalidFeedback,
    InvalidWetMix,
    InvalidCutoff,
    InvalidCompanderAmount,
    InvalidAliasAmount,
    InvalidNoiseFloor,
    InvalidStereoPhase,
    InvalidWarmthDrive,
}

impl BbdChorusError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidStageCount => "斗链级数必须位于 64 至 4096 之间",
            Self::InvalidClockRange => {
                "BBD 时钟频率必须为有限值且满足 1000 Hz <= 下限 <= 上限 <= 250000 Hz"
            }
            Self::InvalidLfoRate => "低频振荡器速率必须为有限值且位于 0.02 Hz 至 12.0 Hz 之间",
            Self::InvalidLfoDepth => "低频振荡器调制深度必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidFeedback => "反馈系数必须为有限值且位于 -0.95 至 0.95 之间",
            Self::InvalidWetMix => "湿声混合比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidCutoff => "滤波截止频率必须为有限值且位于 500 Hz 至 24000 Hz 之间",
            Self::InvalidCompanderAmount => "压扩强度必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidAliasAmount => "时钟混叠强度必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidNoiseFloor => "时钟噪声底电平必须为有限值且位于 0.0 至 0.05 之间",
            Self::InvalidStereoPhase => "立体声相位差必须为有限值且位于 0.0 度至 180.0 度之间",
            Self::InvalidWarmthDrive => "模拟饱和驱动量必须为有限值且位于 0.0 至 1.0 之间",
        }
    }
}

impl fmt::Display for BbdChorusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BbdChipProfile {
    Mn3007,
    Mn3207,
    Mn3005,
    Sad1024,
}

impl BbdChipProfile {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mn3007 => "MN3007 经典暖调合唱",
            Self::Mn3207 => "MN3207 低压暗暖合唱",
            Self::Mn3005 => "MN3005 长斗链深层合奏",
            Self::Sad1024 => "SAD1024 高辨识混叠边缘",
        }
    }

    pub fn stage_count(self) -> usize {
        match self {
            Self::Mn3007 => 1024,
            Self::Mn3207 => 1024,
            Self::Mn3005 => 4096,
            Self::Sad1024 => 512,
        }
    }

    pub fn default_config(self, sample_rate_hz: f64) -> BbdChorusConfig {
        match self {
            Self::Mn3007 => BbdChorusConfig {
                sample_rate_hz,
                stage_count: 1024,
                clock_min_hz: 16000.0,
                clock_max_hz: 64000.0,
                lfo_rate_hz: 0.65,
                lfo_depth: 0.68,
                lfo_waveform: LfoWaveform::Triangle,
                stereo_mode: StereoMode::DualPhase,
                stereo_phase_deg: 90.0,
                feedback: 0.22,
                wet_mix: 0.50,
                anti_alias_cutoff_hz: 6500.0,
                reconstruct_cutoff_hz: 5800.0,
                compander_amount: 0.72,
                alias_amount: 0.45,
                noise_floor: 0.0012,
                warmth_drive: 0.30,
                track_clock_filter: true,
            },
            Self::Mn3207 => BbdChorusConfig {
                sample_rate_hz,
                stage_count: 1024,
                clock_min_hz: 12000.0,
                clock_max_hz: 52000.0,
                lfo_rate_hz: 0.48,
                lfo_depth: 0.74,
                lfo_waveform: LfoWaveform::AsymmetricSine,
                stereo_mode: StereoMode::Dimension,
                stereo_phase_deg: 120.0,
                feedback: 0.28,
                wet_mix: 0.52,
                anti_alias_cutoff_hz: 5200.0,
                reconstruct_cutoff_hz: 4500.0,
                compander_amount: 0.80,
                alias_amount: 0.58,
                noise_floor: 0.0022,
                warmth_drive: 0.42,
                track_clock_filter: true,
            },
            Self::Mn3005 => BbdChorusConfig {
                sample_rate_hz,
                stage_count: 4096,
                clock_min_hz: 24000.0,
                clock_max_hz: 96000.0,
                lfo_rate_hz: 0.32,
                lfo_depth: 0.62,
                lfo_waveform: LfoWaveform::Sine,
                stereo_mode: StereoMode::DualPhase,
                stereo_phase_deg: 135.0,
                feedback: 0.34,
                wet_mix: 0.48,
                anti_alias_cutoff_hz: 6000.0,
                reconstruct_cutoff_hz: 5200.0,
                compander_amount: 0.75,
                alias_amount: 0.35,
                noise_floor: 0.0018,
                warmth_drive: 0.36,
                track_clock_filter: true,
            },
            Self::Sad1024 => BbdChorusConfig {
                sample_rate_hz,
                stage_count: 512,
                clock_min_hz: 10000.0,
                clock_max_hz: 48000.0,
                lfo_rate_hz: 0.92,
                lfo_depth: 0.78,
                lfo_waveform: LfoWaveform::Triangle,
                stereo_mode: StereoMode::DualPhase,
                stereo_phase_deg: 90.0,
                feedback: 0.38,
                wet_mix: 0.46,
                anti_alias_cutoff_hz: 8200.0,
                reconstruct_cutoff_hz: 7400.0,
                compander_amount: 0.60,
                alias_amount: 0.78,
                noise_floor: 0.0028,
                warmth_drive: 0.48,
                track_clock_filter: false,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    AsymmetricSine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoMode {
    DualPhase,
    Dimension,
    MonoSum,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BbdChorusConfig {
    pub sample_rate_hz: f64,
    pub stage_count: usize,
    pub clock_min_hz: f64,
    pub clock_max_hz: f64,
    pub lfo_rate_hz: f64,
    pub lfo_depth: f64,
    pub lfo_waveform: LfoWaveform,
    pub stereo_mode: StereoMode,
    pub stereo_phase_deg: f64,
    pub feedback: f64,
    pub wet_mix: f64,
    pub anti_alias_cutoff_hz: f64,
    pub reconstruct_cutoff_hz: f64,
    pub compander_amount: f64,
    pub alias_amount: f64,
    pub noise_floor: f64,
    pub warmth_drive: f64,
    pub track_clock_filter: bool,
}

impl Default for BbdChorusConfig {
    fn default() -> Self {
        BbdChipProfile::Mn3007.default_config(48000.0)
    }
}

impl BbdChorusConfig {
    pub fn validate(&self) -> Result<(), BbdChorusError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(BbdChorusError::InvalidSampleRate);
        }
        if self.stage_count < MIN_BBD_STAGES || self.stage_count > MAX_BBD_STAGES {
            return Err(BbdChorusError::InvalidStageCount);
        }
        if !self.clock_min_hz.is_finite()
            || !self.clock_max_hz.is_finite()
            || self.clock_min_hz < MIN_CLOCK_HZ
            || self.clock_max_hz > MAX_CLOCK_HZ
            || self.clock_min_hz > self.clock_max_hz
        {
            return Err(BbdChorusError::InvalidClockRange);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < MIN_LFO_RATE_HZ
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(BbdChorusError::InvalidLfoRate);
        }
        if !self.lfo_depth.is_finite() || self.lfo_depth < 0.0 || self.lfo_depth > 1.0 {
            return Err(BbdChorusError::InvalidLfoDepth);
        }
        if !self.feedback.is_finite()
            || self.feedback < -MAX_FEEDBACK
            || self.feedback > MAX_FEEDBACK
        {
            return Err(BbdChorusError::InvalidFeedback);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(BbdChorusError::InvalidWetMix);
        }
        if !self.anti_alias_cutoff_hz.is_finite()
            || self.anti_alias_cutoff_hz < MIN_CUTOFF_HZ
            || self.anti_alias_cutoff_hz > MAX_CUTOFF_HZ
            || !self.reconstruct_cutoff_hz.is_finite()
            || self.reconstruct_cutoff_hz < MIN_CUTOFF_HZ
            || self.reconstruct_cutoff_hz > MAX_CUTOFF_HZ
        {
            return Err(BbdChorusError::InvalidCutoff);
        }
        if !self.compander_amount.is_finite()
            || self.compander_amount < 0.0
            || self.compander_amount > 1.0
        {
            return Err(BbdChorusError::InvalidCompanderAmount);
        }
        if !self.alias_amount.is_finite() || self.alias_amount < 0.0 || self.alias_amount > 1.0 {
            return Err(BbdChorusError::InvalidAliasAmount);
        }
        if !self.noise_floor.is_finite()
            || self.noise_floor < 0.0
            || self.noise_floor > MAX_NOISE_FLOOR
        {
            return Err(BbdChorusError::InvalidNoiseFloor);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > MAX_STEREO_PHASE_DEG
        {
            return Err(BbdChorusError::InvalidStereoPhase);
        }
        if !self.warmth_drive.is_finite() || self.warmth_drive < 0.0 || self.warmth_drive > 1.0 {
            return Err(BbdChorusError::InvalidWarmthDrive);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BbdChorusTelemetry {
    pub clock_left_hz: f32,
    pub clock_right_hz: f32,
    pub delay_left_ms: f32,
    pub delay_right_ms: f32,
    pub nyquist_left_hz: f32,
    pub nyquist_right_hz: f32,
    pub alias_intensity: f32,
    pub compander_gain_left: f32,
    pub compander_gain_right: f32,
    pub peak_output: f32,
    pub active_stages: usize,
}

#[derive(Clone, Copy, Debug)]
struct BiquadLowpass {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
    last_cutoff_hz: f64,
}

impl BiquadLowpass {
    fn new() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
            last_cutoff_hz: -1.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn update_coefficients(&mut self, sample_rate_hz: f64, cutoff_hz: f64, q: f64) {
        let safe_sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let max_fc = safe_sr * 0.45;
        let fc = clamp_f64(cutoff_hz, 40.0, max_fc);
        if abs_f64(fc - self.last_cutoff_hz) < 1.0 {
            return;
        }
        self.last_cutoff_hz = fc;
        let omega = TWO_PI * fc / safe_sr;
        let sn = sin_rad(omega);
        let cs = cos_rad(omega);
        let alpha = sn / (2.0 * clamp_f64(q, 0.25, 4.0));
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = ((1.0 - cs) * 0.5) * inv_a0;
        self.b1 = (1.0 - cs) * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cs) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        sanitize_f64(y)
    }
}

#[derive(Clone, Copy, Debug)]
struct FourthOrderButterworth {
    stage1: BiquadLowpass,
    stage2: BiquadLowpass,
}

impl FourthOrderButterworth {
    fn new() -> Self {
        Self {
            stage1: BiquadLowpass::new(),
            stage2: BiquadLowpass::new(),
        }
    }

    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    fn configure(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        self.stage1
            .update_coefficients(sample_rate_hz, cutoff_hz, BUTTERWORTH_Q_STAGE1);
        self.stage2
            .update_coefficients(sample_rate_hz, cutoff_hz, BUTTERWORTH_Q_STAGE2);
    }

    fn process(&mut self, input: f64) -> f64 {
        let mid = self.stage1.process(input);
        self.stage2.process(mid)
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    prev_x: f64,
    prev_y: f64,
    r: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let safe_sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        Self {
            prev_x: 0.0,
            prev_y: 0.0,
            r: exp_neg(TWO_PI * 12.0 / safe_sr),
        }
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        let safe_sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        self.r = exp_neg(TWO_PI * 12.0 / safe_sr);
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = x - self.prev_x + self.r * self.prev_y;
        self.prev_x = x;
        self.prev_y = sanitize_f64(y);
        self.prev_y
    }
}

#[derive(Clone, Copy, Debug)]
struct Compander {
    env_comp: f64,
    env_exp: f64,
    attack_coeff: f64,
    release_coeff: f64,
    last_gain: f64,
}

impl Compander {
    fn new(sample_rate_hz: f64) -> Self {
        let mut c = Self {
            env_comp: 0.0,
            env_exp: 0.0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            last_gain: 1.0,
        };
        c.set_sample_rate(sample_rate_hz);
        c
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        let safe_sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        self.attack_coeff = 1.0 - exp_neg(1.0 / (0.008 * safe_sr));
        self.release_coeff = 1.0 - exp_neg(1.0 / (0.095 * safe_sr));
    }

    fn reset(&mut self) {
        self.env_comp = 0.0;
        self.env_exp = 0.0;
        self.last_gain = 1.0;
    }

    fn compress(&mut self, input: f64, amount: f64) -> f64 {
        let x = sanitize_f64(input);
        let level = abs_f64(x);
        let coeff = if level > self.env_comp {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env_comp += (level - self.env_comp) * coeff;
        let safe_env = clamp_f64(self.env_comp, 1e-4, 4.0);
        let gain_2to1 = 1.0 / sqrt_pos(safe_env + 0.015);
        let gain = 1.0 + (clamp_f64(gain_2to1, 0.35, 3.2) - 1.0) * clamp_f64(amount, 0.0, 1.0);
        self.last_gain = gain;
        sanitize_f64(x * gain)
    }

    fn expand(&mut self, input: f64, amount: f64) -> f64 {
        let x = sanitize_f64(input);
        let level = abs_f64(x);
        let coeff = if level > self.env_exp {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env_exp += (level - self.env_exp) * coeff;
        let safe_env = clamp_f64(self.env_exp, 0.0, 4.0);
        let gain_1to2 = sqrt_pos(safe_env + 0.015);
        let gain = 1.0 + (clamp_f64(gain_1to2, 0.3125, 2.8) - 1.0) * clamp_f64(amount, 0.0, 1.0);
        sanitize_f64(x * gain)
    }
}

#[derive(Clone, Debug)]
struct BbdBucketLine {
    buckets: [f32; MAX_BBD_STAGES],
    write_pos: usize,
    clock_phase: f64,
    prev_out: f64,
    held_out: f64,
    droop_state: f64,
    clock_bleed_phase: f64,
    lfsr: u32,
}

impl BbdBucketLine {
    fn new(seed: u32) -> Self {
        Self {
            buckets: [0.0; MAX_BBD_STAGES],
            write_pos: 0,
            clock_phase: 0.0,
            prev_out: 0.0,
            held_out: 0.0,
            droop_state: 0.0,
            clock_bleed_phase: 0.0,
            lfsr: if seed == 0 { LFSR_SEED_LEFT } else { seed },
        }
    }

    fn reset(&mut self, seed: u32) {
        self.buckets.fill(0.0);
        self.write_pos = 0;
        self.clock_phase = 0.0;
        self.prev_out = 0.0;
        self.held_out = 0.0;
        self.droop_state = 0.0;
        self.clock_bleed_phase = 0.0;
        self.lfsr = if seed == 0 { LFSR_SEED_LEFT } else { seed };
    }

    fn next_noise(&mut self) -> f64 {
        let mut x = self.lfsr;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.lfsr = x;
        let signed = (x as f64) * (2.0 / 4294967295.0) - 1.0;
        signed
    }

    fn step(
        &mut self,
        input: f64,
        clock_hz: f64,
        sample_rate_hz: f64,
        stage_count: usize,
        alias_amount: f64,
        noise_floor: f64,
        warmth_drive: f64,
    ) -> f64 {
        let stages = stage_count.clamp(MIN_BBD_STAGES, MAX_BBD_STAGES);
        let safe_sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let safe_clk = clamp_f64(clock_hz, MIN_CLOCK_HZ, MAX_CLOCK_HZ);
        let phase_inc = safe_clk / safe_sr;
        self.clock_phase += phase_inc;
        self.clock_bleed_phase = rem_euclid_1(self.clock_bleed_phase + (safe_clk * 0.5) / safe_sr);

        let effective_steps = clamp_f64(floor_f64(self.clock_phase), 0.0, 32.0) as usize;
        if effective_steps > 0 {
            self.clock_phase -= effective_steps as f64;
            if self.clock_phase > 1.0 {
                self.clock_phase = rem_euclid_1(self.clock_phase);
            }
            let droop_alpha = 0.9992 - warmth_drive * 0.0018;
            let drive = 1.0 + warmth_drive * 2.2;
            let mut s = 0usize;
            while s < effective_steps {
                let frac = (s + 1) as f64 / effective_steps as f64;
                let staged = input * (0.85 + 0.15 * frac);
                let sat = soft_clip_bbd(staged * drive) / (0.65 + 0.35 * drive);
                self.droop_state = self.droop_state * (1.0 - droop_alpha) + sat * droop_alpha;
                let noise = self.next_noise() * noise_floor;
                let bleed = sin_rad(TWO_PI * self.clock_bleed_phase) * noise_floor * 0.18;
                let bucket_val = sanitize_f64(self.droop_state + noise + bleed);

                let read_pos = (self.write_pos + MAX_BBD_STAGES - (stages - 1)) % MAX_BBD_STAGES;
                self.prev_out = self.held_out;
                self.held_out = self.buckets[read_pos] as f64;

                self.buckets[self.write_pos] = clamp_f32(bucket_val as f32, -2.0, 2.0);
                self.write_pos = (self.write_pos + 1) % MAX_BBD_STAGES;
                s += 1;
            }
        }

        let frac = clamp_f64(self.clock_phase, 0.0, 1.0);
        let smooth_out = self.prev_out + (self.held_out - self.prev_out) * frac;
        let zoh_out = self.held_out;
        let blend = clamp_f64(alias_amount, 0.0, 1.0);
        sanitize_f64(smooth_out * (1.0 - blend) + zoh_out * blend)
    }
}

#[derive(Clone, Debug)]
struct BbdChorusChannel {
    anti_alias: FourthOrderButterworth,
    reconstruct: FourthOrderButterworth,
    compander: Compander,
    line: BbdBucketLine,
    dc_blocker: DcBlocker,
    feedback_state: f64,
    seed: u32,
}

impl BbdChorusChannel {
    fn new(sample_rate_hz: f64, seed: u32) -> Self {
        Self {
            anti_alias: FourthOrderButterworth::new(),
            reconstruct: FourthOrderButterworth::new(),
            compander: Compander::new(sample_rate_hz),
            line: BbdBucketLine::new(seed),
            dc_blocker: DcBlocker::new(sample_rate_hz),
            feedback_state: 0.0,
            seed,
        }
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        self.compander.set_sample_rate(sample_rate_hz);
        self.dc_blocker.set_sample_rate(sample_rate_hz);
    }

    fn reset(&mut self) {
        self.anti_alias.reset();
        self.reconstruct.reset();
        self.compander.reset();
        self.line.reset(self.seed);
        self.dc_blocker.reset();
        self.feedback_state = 0.0;
    }

    fn process(&mut self, input: f64, clock_hz: f64, config: &BbdChorusConfig) -> f64 {
        let nyquist = clock_hz * 0.5;
        let aa_fc = if config.track_clock_filter {
            min_f64(config.anti_alias_cutoff_hz, nyquist * 0.86)
        } else {
            config.anti_alias_cutoff_hz
        };
        let rec_fc = if config.track_clock_filter {
            min_f64(config.reconstruct_cutoff_hz, nyquist * 0.78)
        } else {
            config.reconstruct_cutoff_hz
        };

        self.anti_alias.configure(config.sample_rate_hz, aa_fc);
        self.reconstruct.configure(config.sample_rate_hz, rec_fc);

        let fb_in = sanitize_f64(input + self.feedback_state * config.feedback);
        let filtered_in = self.anti_alias.process(fb_in);
        let compressed = self
            .compander
            .compress(filtered_in, config.compander_amount);
        let delayed = self.line.step(
            compressed,
            clock_hz,
            config.sample_rate_hz,
            config.stage_count,
            config.alias_amount,
            config.noise_floor,
            config.warmth_drive,
        );
        let reconstructed = self.reconstruct.process(delayed);
        let expanded = self
            .compander
            .expand(reconstructed, config.compander_amount);
        let clean = self.dc_blocker.process(expanded);
        self.feedback_state = tanh_approx(clean * 0.85);
        sanitize_f64(clean)
    }
}

#[derive(Clone, Debug)]
pub struct BbdChorusDsp {
    config: BbdChorusConfig,
    left: BbdChorusChannel,
    right: BbdChorusChannel,
    lfo_phase: f64,
    last_clock_left_hz: f64,
    last_clock_right_hz: f64,
    peak_output: f64,
}

impl BbdChorusDsp {
    pub fn new(config: BbdChorusConfig) -> Result<Self, BbdChorusError> {
        config.validate()?;
        let mid_clock = (config.clock_min_hz + config.clock_max_hz) * 0.5;
        Ok(Self {
            config,
            left: BbdChorusChannel::new(config.sample_rate_hz, LFSR_SEED_LEFT),
            right: BbdChorusChannel::new(config.sample_rate_hz, LFSR_SEED_RIGHT),
            lfo_phase: 0.0,
            last_clock_left_hz: mid_clock,
            last_clock_right_hz: mid_clock,
            peak_output: 0.0,
        })
    }

    pub fn from_profile(
        profile: BbdChipProfile,
        sample_rate_hz: f64,
    ) -> Result<Self, BbdChorusError> {
        Self::new(profile.default_config(sample_rate_hz))
    }

    pub fn config(&self) -> &BbdChorusConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: BbdChorusConfig) -> Result<(), BbdChorusError> {
        config.validate()?;
        let sr_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1e-6;
        self.config = config;
        if sr_changed {
            self.left.set_sample_rate(config.sample_rate_hz);
            self.right.set_sample_rate(config.sample_rate_hz);
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.lfo_phase = 0.0;
        let mid_clock = (self.config.clock_min_hz + self.config.clock_max_hz) * 0.5;
        self.last_clock_left_hz = mid_clock;
        self.last_clock_right_hz = mid_clock;
        self.peak_output = 0.0;
    }

    pub fn process_sample(&mut self, in_left: f32, in_right: f32) -> (f32, f32) {
        let dry_l = sanitize_f64(in_left as f64);
        let dry_r = sanitize_f64(in_right as f64);

        let phase_offset = self.config.stereo_phase_deg / 360.0;
        let lfo_l = eval_lfo(self.lfo_phase, self.config.lfo_waveform);
        let lfo_r = eval_lfo(
            rem_euclid_1(self.lfo_phase + phase_offset),
            self.config.lfo_waveform,
        );

        let (clk_l, clk_r) = match self.config.stereo_mode {
            StereoMode::MonoSum => {
                let c = self.modulated_clock_hz(lfo_l);
                (c, c)
            }
            StereoMode::DualPhase => (
                self.modulated_clock_hz(lfo_l),
                self.modulated_clock_hz(lfo_r),
            ),
            StereoMode::Dimension => (
                self.modulated_clock_hz(lfo_l),
                self.modulated_clock_hz(-lfo_l),
            ),
        };
        self.last_clock_left_hz = clk_l;
        self.last_clock_right_hz = clk_r;

        let (chan_in_l, chan_in_r) = match self.config.stereo_mode {
            StereoMode::MonoSum => {
                let m = (dry_l + dry_r) * 0.5;
                (m, m)
            }
            StereoMode::DualPhase | StereoMode::Dimension => (dry_l, dry_r),
        };

        let raw_wet_l = self.left.process(chan_in_l, clk_l, &self.config);
        let raw_wet_r = self.right.process(chan_in_r, clk_r, &self.config);

        let (wet_l, wet_r) = match self.config.stereo_mode {
            StereoMode::Dimension => {
                let mid = (raw_wet_l + raw_wet_r) * 0.5;
                let side = (raw_wet_l - raw_wet_r) * 0.65;
                (mid + side, mid - side)
            }
            StereoMode::MonoSum => {
                let m = (raw_wet_l + raw_wet_r) * 0.5;
                (m, m)
            }
            StereoMode::DualPhase => (raw_wet_l, raw_wet_r),
        };

        let mix = clamp_f64(self.config.wet_mix, 0.0, 1.0);
        let dry_gain = 1.0 - mix * 0.5;
        let out_l = if mix <= 0.0 {
            dry_l
        } else {
            sanitize_f64(dry_l * dry_gain + wet_l * mix)
        };
        let out_r = if mix <= 0.0 {
            dry_r
        } else {
            sanitize_f64(dry_r * dry_gain + wet_r * mix)
        };

        let peak = max_f64(abs_f64(out_l), abs_f64(out_r));
        self.peak_output = max_f64(self.peak_output * 0.9995, peak);

        self.lfo_phase =
            rem_euclid_1(self.lfo_phase + self.config.lfo_rate_hz / self.config.sample_rate_hz);

        (
            clamp_f32(out_l as f32, -2.0, 2.0),
            clamp_f32(out_r as f32, -2.0, 2.0),
        )
    }

    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        let len = if left.len() < right.len() {
            left.len()
        } else {
            right.len()
        };
        let mut idx = 0usize;
        while idx < len {
            let (ol, or) = self.process_sample(left[idx], right[idx]);
            left[idx] = ol;
            right[idx] = or;
            idx += 1;
        }
    }

    pub fn current_clock_hz(&self) -> (f32, f32) {
        (
            self.last_clock_left_hz as f32,
            self.last_clock_right_hz as f32,
        )
    }

    pub fn current_delay_ms(&self) -> (f32, f32) {
        let stages = self.config.stage_count as f64;
        let dl = stages / (2.0 * clamp_f64(self.last_clock_left_hz, MIN_CLOCK_HZ, MAX_CLOCK_HZ))
            * 1000.0;
        let dr = stages / (2.0 * clamp_f64(self.last_clock_right_hz, MIN_CLOCK_HZ, MAX_CLOCK_HZ))
            * 1000.0;
        (dl as f32, dr as f32)
    }

    pub fn telemetry(&self) -> BbdChorusTelemetry {
        let (dl, dr) = self.current_delay_ms();
        let avg_nyq = (self.last_clock_left_hz + self.last_clock_right_hz) * 0.25;
        let alias_ratio = if avg_nyq > 1.0 {
            clamp_f64(
                self.config.anti_alias_cutoff_hz / avg_nyq * self.config.alias_amount,
                0.0,
                1.0,
            )
        } else {
            0.0
        };
        BbdChorusTelemetry {
            clock_left_hz: self.last_clock_left_hz as f32,
            clock_right_hz: self.last_clock_right_hz as f32,
            delay_left_ms: dl,
            delay_right_ms: dr,
            nyquist_left_hz: (self.last_clock_left_hz * 0.5) as f32,
            nyquist_right_hz: (self.last_clock_right_hz * 0.5) as f32,
            alias_intensity: alias_ratio as f32,
            compander_gain_left: self.left.compander.last_gain as f32,
            compander_gain_right: self.right.compander.last_gain as f32,
            peak_output: self.peak_output as f32,
            active_stages: self.config.stage_count,
        }
    }

    fn modulated_clock_hz(&self, lfo_bipolar: f64) -> f64 {
        let span = self.config.clock_max_hz - self.config.clock_min_hz;
        let center = self.config.clock_min_hz + span * 0.5;
        let half_span = span * 0.5 * clamp_f64(self.config.lfo_depth, 0.0, 1.0);
        let shaped = clamp_f64(center + half_span * lfo_bipolar, MIN_CLOCK_HZ, MAX_CLOCK_HZ);
        sanitize_f64(shaped)
    }
}

fn eval_lfo(phase: f64, waveform: LfoWaveform) -> f64 {
    let p = rem_euclid_1(phase);
    match waveform {
        LfoWaveform::Sine => sin_rad(p * TWO_PI),
        LfoWaveform::Triangle => {
            if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            }
        }
        LfoWaveform::AsymmetricSine => {
            let warped = if p < 0.62 {
                (p / 0.62) * 0.5
            } else {
                0.5 + ((p - 0.62) / 0.38) * 0.5
            };
            sin_rad(warped * TWO_PI)
        }
    }
}

pub(crate) fn sin_rad(x: f64) -> f64 {
    let mut t = x * INV_TWO_PI;
    t -= floor_f64(t);
    let mut ang = t * TWO_PI;
    if ang > PI {
        ang -= TWO_PI;
    }
    let sign = if ang < 0.0 { -1.0 } else { 1.0 };
    let mut a = abs_f64(ang);
    if a > HALF_PI {
        a = PI - a;
    }
    let a2 = a * a;
    let poly = a
        * (1.0
            + a2 * (-0.1666666664
                + a2 * (0.0083333315 + a2 * (-0.0001984090 + a2 * 0.0000027526))));
    clamp_f64(sign * poly, -1.0, 1.0)
}

pub(crate) fn cos_rad(x: f64) -> f64 {
    sin_rad(x + HALF_PI)
}

pub(crate) fn tanh_approx(x: f64) -> f64 {
    let v = clamp_f64(sanitize_f64(x), -3.0, 3.0);
    let v2 = v * v;
    clamp_f64(v * (27.0 + v2) / (27.0 + 9.0 * v2), -1.0, 1.0)
}

fn soft_clip_bbd(x: f64) -> f64 {
    let v = sanitize_f64(x);
    let asym = v + 0.045 * v * v;
    tanh_approx(asym)
}

pub(crate) fn exp_neg(x: f64) -> f64 {
    let v = clamp_f64(sanitize_f64(x), 0.0, 20.0);
    if v == 0.0 {
        return 1.0;
    }
    let mut base = 1.0 - v * 0.0625;
    if base < 0.0 {
        base = 0.0;
    }
    let mut y = base * base;
    y *= y;
    y *= y;
    y *= y;
    clamp_f64(y, 0.0, 1.0)
}

pub(crate) fn sqrt_pos(x: f64) -> f64 {
    let v = sanitize_f64(x);
    if v <= 0.0 {
        return 0.0;
    }
    let mut g = if v > 1.0 { v * 0.5 } else { 1.0 };
    let mut i = 0usize;
    while i < 8 {
        g = 0.5 * (g + v / g);
        i += 1;
    }
    sanitize_f64(g)
}

fn sanitize_f64(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn floor_f64(x: f64) -> f64 {
    let v = sanitize_f64(x);
    let truncated = v as i64;
    let tf = truncated as f64;
    if v < tf { tf - 1.0 } else { tf }
}

fn rem_euclid_1(x: f64) -> f64 {
    let v = sanitize_f64(x);
    let r = v - floor_f64(v);
    clamp_f64(r, 0.0, 0.999999999999)
}

#[cfg(test)]
mod tests;
