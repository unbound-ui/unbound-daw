use core::error::Error;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 4096;
const DENORMAL_FLOOR: f32 = 1.0e-20;
const TAU: f32 = core::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdChorusError {
    InvalidSampleRate,
    InvalidRateHz,
    InvalidDepth,
    InvalidDelayMs,
    InvalidFeedback,
    InvalidStereoPhase,
    InvalidMix,
    InvalidDrive,
    InvalidToneHz,
    InvalidPreEmphasis,
    InvalidBbdStages,
    InvalidClockNoise,
    MismatchedChannelLengths,
    OddInterleavedLength,
    EmptyBuffer,
}

impl fmt::Display for BbdChorusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                write!(f, "采样率必须为有限值且位于 8000 Hz 至 192000 Hz 之间")
            }
            Self::InvalidRateHz => {
                write!(f, "调制速率必须为有限值且位于 0.05 Hz 至 12.0 Hz 之间")
            }
            Self::InvalidDepth => {
                write!(f, "调制深度必须为有限值且位于 0.0 至 1.0 之间")
            }
            Self::InvalidDelayMs => {
                write!(f, "基础延迟必须为有限值且位于 1.0 ms 至 25.0 ms 之间")
            }
            Self::InvalidFeedback => {
                write!(f, "反馈系数必须为有限值且位于 -0.85 至 0.85 之间")
            }
            Self::InvalidStereoPhase => {
                write!(f, "立体声相位差必须为有限值且位于 0.0° 至 180.0° 之间")
            }
            Self::InvalidMix => {
                write!(f, "干湿比混合系数必须为有限值且位于 0.0 至 1.0 之间")
            }
            Self::InvalidDrive => {
                write!(f, "模拟激励强度必须为有限值且位于 0.0 至 1.0 之间")
            }
            Self::InvalidToneHz => {
                write!(
                    f,
                    "重建低通截止频率必须为有限值且位于 500 Hz 至 16000 Hz 之间"
                )
            }
            Self::InvalidPreEmphasis => {
                write!(f, "预加重强度必须为有限值且位于 0.0 至 1.0 之间")
            }
            Self::InvalidBbdStages => {
                write!(f, "BBD 斗链级数仅支持 256、512、1024 或 2048")
            }
            Self::InvalidClockNoise => {
                write!(f, "时钟底噪系数必须为有限值且位于 0.0 至 0.01 之间")
            }
            Self::MismatchedChannelLengths => {
                write!(f, "左右声道缓冲区长度不一致")
            }
            Self::OddInterleavedLength => {
                write!(f, "交错立体声缓冲区长度必须为偶数")
            }
            Self::EmptyBuffer => {
                write!(f, "待处理音频缓冲区不能为空")
            }
        }
    }
}

impl Error for BbdChorusError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdChorusMode {
    ModeI,
    ModeIi,
    Dimension,
    Vibrato,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbdChorusConfig {
    pub sample_rate_hz: f32,
    pub mode: BbdChorusMode,
    pub rate_hz: f32,
    pub depth: f32,
    pub base_delay_ms: f32,
    pub feedback: f32,
    pub stereo_phase_deg: f32,
    pub mix: f32,
    pub drive: f32,
    pub tone_hz: f32,
    pub pre_emphasis: f32,
    pub bbd_stages: u16,
    pub clock_noise_amount: f32,
    pub bypass: bool,
}

impl Default for BbdChorusConfig {
    fn default() -> Self {
        Self::mode_i(48_000.0)
    }
}

impl BbdChorusConfig {
    pub fn mode_i(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            mode: BbdChorusMode::ModeI,
            rate_hz: 0.55,
            depth: 0.42,
            base_delay_ms: 6.2,
            feedback: 0.14,
            stereo_phase_deg: 120.0,
            mix: 0.48,
            drive: 0.22,
            tone_hz: 6800.0,
            pre_emphasis: 0.38,
            bbd_stages: 512,
            clock_noise_amount: 0.00018,
            bypass: false,
        }
    }

    pub fn mode_ii(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            mode: BbdChorusMode::ModeIi,
            rate_hz: 0.92,
            depth: 0.68,
            base_delay_ms: 8.8,
            feedback: 0.26,
            stereo_phase_deg: 165.0,
            mix: 0.55,
            drive: 0.32,
            tone_hz: 5800.0,
            pre_emphasis: 0.48,
            bbd_stages: 1024,
            clock_noise_amount: 0.00024,
            bypass: false,
        }
    }

    pub fn dimension(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            mode: BbdChorusMode::Dimension,
            rate_hz: 0.42,
            depth: 0.58,
            base_delay_ms: 10.5,
            feedback: -0.22,
            stereo_phase_deg: 180.0,
            mix: 0.50,
            drive: 0.18,
            tone_hz: 7200.0,
            pre_emphasis: 0.42,
            bbd_stages: 1024,
            clock_noise_amount: 0.00016,
            bypass: false,
        }
    }

    pub fn vibrato(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            mode: BbdChorusMode::Vibrato,
            rate_hz: 4.8,
            depth: 0.52,
            base_delay_ms: 5.5,
            feedback: 0.0,
            stereo_phase_deg: 90.0,
            mix: 1.0,
            drive: 0.25,
            tone_hz: 6400.0,
            pre_emphasis: 0.35,
            bbd_stages: 512,
            clock_noise_amount: 0.00012,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), BbdChorusError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8_000.0
            || self.sample_rate_hz > 192_000.0
        {
            return Err(BbdChorusError::InvalidSampleRate);
        }
        if !self.rate_hz.is_finite() || self.rate_hz < 0.05 || self.rate_hz > 12.0 {
            return Err(BbdChorusError::InvalidRateHz);
        }
        if !self.depth.is_finite() || self.depth < 0.0 || self.depth > 1.0 {
            return Err(BbdChorusError::InvalidDepth);
        }
        if !self.base_delay_ms.is_finite() || self.base_delay_ms < 1.0 || self.base_delay_ms > 25.0
        {
            return Err(BbdChorusError::InvalidDelayMs);
        }
        if !self.feedback.is_finite() || self.feedback < -0.85 || self.feedback > 0.85 {
            return Err(BbdChorusError::InvalidFeedback);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > 180.0
        {
            return Err(BbdChorusError::InvalidStereoPhase);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(BbdChorusError::InvalidMix);
        }
        if !self.drive.is_finite() || self.drive < 0.0 || self.drive > 1.0 {
            return Err(BbdChorusError::InvalidDrive);
        }
        if !self.tone_hz.is_finite() || self.tone_hz < 500.0 || self.tone_hz > 16_000.0 {
            return Err(BbdChorusError::InvalidToneHz);
        }
        if !self.pre_emphasis.is_finite() || self.pre_emphasis < 0.0 || self.pre_emphasis > 1.0 {
            return Err(BbdChorusError::InvalidPreEmphasis);
        }
        if !matches!(self.bbd_stages, 256 | 512 | 1024 | 2048) {
            return Err(BbdChorusError::InvalidBbdStages);
        }
        if !self.clock_noise_amount.is_finite()
            || self.clock_noise_amount < 0.0
            || self.clock_noise_amount > 0.01
        {
            return Err(BbdChorusError::InvalidClockNoise);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BbdTelemetry {
    pub peak_in: f32,
    pub peak_out: f32,
    pub wet_rms: f32,
    pub lfo_left: f32,
    pub lfo_right: f32,
    pub delay_ms_left: f32,
    pub delay_ms_right: f32,
    pub clock_hz_left: f32,
    pub clock_hz_right: f32,
    pub clipped_samples: u64,
    pub nan_sanitized_count: u64,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleFilter {
    alpha: f32,
    z1: f32,
}

impl OnePoleFilter {
    fn new() -> Self {
        Self {
            alpha: 0.0,
            z1: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        let nyquist = sample_rate_hz * 0.45;
        let fc = clamp_f32(cutoff_hz, 10.0, nyquist);
        let x = TAU * fc / sample_rate_hz;
        self.alpha = clamp_f32(1.0 - exp_neg_f32(x), 0.0001, 0.9999);
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }

    fn process_lp(&mut self, input: f32) -> f32 {
        self.z1 = flush_denormal(self.z1 + self.alpha * (input - self.z1));
        self.z1
    }

    fn process_hp(&mut self, input: f32) -> f32 {
        input - self.process_lp(input)
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadLowpass {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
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
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32, q: f32) {
        let nyquist = sample_rate_hz * 0.45;
        let fc = clamp_f32(cutoff_hz, 20.0, nyquist);
        let omega = fc / sample_rate_hz;
        let sn = sin_unit_f32(omega);
        let cs = cos_unit_f32(omega);
        let alpha = sn / (2.0 * clamp_f32(q, 0.2, 4.0));
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b1 = (1.0 - cs) * inv_a0;
        let b0 = b1 * 0.5;
        self.b0 = b0;
        self.b1 = b1;
        self.b2 = b0;
        self.a1 = (-2.0 * cs) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let out = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * out + self.z2;
        let next_z2 = self.b2 * input - self.a2 * out;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        flush_denormal(out)
    }
}

#[derive(Debug, Clone)]
struct BbdDelayLine {
    buf: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
}

impl BbdDelayLine {
    fn new() -> Self {
        Self {
            buf: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        for slot in &mut self.buf {
            *slot = 0.0;
        }
        self.write_pos = 0;
    }

    fn push(&mut self, sample: f32) {
        self.buf[self.write_pos] = flush_denormal(sample);
        self.write_pos = (self.write_pos + 1) & (MAX_DELAY_SAMPLES - 1);
    }

    fn read_hermite(&self, delay_samples: f32) -> f32 {
        let max_d = (MAX_DELAY_SAMPLES - 4) as f32;
        let clamped = clamp_f32(delay_samples, 1.0, max_d);
        let int_delay = clamped as usize;
        let frac = clamped - int_delay as f32;
        let base = (self.write_pos + MAX_DELAY_SAMPLES - int_delay) & (MAX_DELAY_SAMPLES - 1);
        let xm1 = self.buf[(base + 1) & (MAX_DELAY_SAMPLES - 1)];
        let x0 = self.buf[base];
        let x1 = self.buf[(base + MAX_DELAY_SAMPLES - 1) & (MAX_DELAY_SAMPLES - 1)];
        let x2 = self.buf[(base + MAX_DELAY_SAMPLES - 2) & (MAX_DELAY_SAMPLES - 1)];
        let c0 = x0;
        let c1 = 0.5 * (x1 - xm1);
        let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
        let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    }
}

#[derive(Debug, Clone, Copy)]
struct BbdCompander {
    env: f32,
    attack: f32,
    release: f32,
}

impl BbdCompander {
    fn new(sample_rate_hz: f32) -> Self {
        let mut s = Self {
            env: 0.0,
            attack: 0.0,
            release: 0.0,
        };
        s.set_sample_rate(sample_rate_hz);
        s
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f32) {
        self.attack = 1.0 - exp_neg_f32(1.0 / (0.008 * sample_rate_hz));
        self.release = 1.0 - exp_neg_f32(1.0 / (0.120 * sample_rate_hz));
    }

    fn reset(&mut self) {
        self.env = 0.0;
    }

    fn compress(&mut self, input: f32) -> (f32, f32) {
        let mag = abs_f32(input);
        let coeff = if mag > self.env {
            self.attack
        } else {
            self.release
        };
        self.env = flush_denormal(self.env + coeff * (mag - self.env));
        let norm = clamp_f32(self.env, 0.02, 2.0);
        let gain = 1.0 / (0.5 + 0.5 * norm);
        (input * gain, norm)
    }

    fn expand(&self, delayed: f32, env_norm: f32) -> f32 {
        let restore = 0.5 + 0.5 * env_norm;
        delayed * restore
    }
}

#[derive(Debug, Clone, Copy)]
struct ClockNoisePrng {
    state: u32,
}

impl ClockNoisePrng {
    fn new(seed: u32) -> Self {
        let s = if seed == 0 { 0x6D2B_79F5 } else { seed };
        Self { state: s }
    }

    fn reset(&mut self, seed: u32) {
        self.state = if seed == 0 { 0x6D2B_79F5 } else { seed };
    }

    fn next_bipolar(&mut self) -> f32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        let unit = (x & 0x00FF_FFFF) as f32 / 8_388_608.0;
        unit - 1.0
    }
}

#[derive(Debug, Clone)]
pub struct AnalogChorusBbdProcessor {
    config: BbdChorusConfig,
    delay_left: BbdDelayLine,
    delay_right: BbdDelayLine,
    pre_hp_left: OnePoleFilter,
    pre_hp_right: OnePoleFilter,
    de_lp_left: OnePoleFilter,
    de_lp_right: OnePoleFilter,
    anti_alias_left: BiquadLowpass,
    anti_alias_right: BiquadLowpass,
    recon_left: BiquadLowpass,
    recon_right: BiquadLowpass,
    dc_block_left: OnePoleFilter,
    dc_block_right: OnePoleFilter,
    compander_left: BbdCompander,
    compander_right: BbdCompander,
    noise_left: ClockNoisePrng,
    noise_right: ClockNoisePrng,
    lfo_phase: f32,
    fb_left: f32,
    fb_right: f32,
    last_telemetry: BbdTelemetry,
}

impl AnalogChorusBbdProcessor {
    pub fn new(config: BbdChorusConfig) -> Result<Self, BbdChorusError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let mut proc = Self {
            config,
            delay_left: BbdDelayLine::new(),
            delay_right: BbdDelayLine::new(),
            pre_hp_left: OnePoleFilter::new(),
            pre_hp_right: OnePoleFilter::new(),
            de_lp_left: OnePoleFilter::new(),
            de_lp_right: OnePoleFilter::new(),
            anti_alias_left: BiquadLowpass::new(),
            anti_alias_right: BiquadLowpass::new(),
            recon_left: BiquadLowpass::new(),
            recon_right: BiquadLowpass::new(),
            dc_block_left: OnePoleFilter::new(),
            dc_block_right: OnePoleFilter::new(),
            compander_left: BbdCompander::new(sr),
            compander_right: BbdCompander::new(sr),
            noise_left: ClockNoisePrng::new(0x51A7_9B31),
            noise_right: ClockNoisePrng::new(0xA7C3_24E9),
            lfo_phase: 0.0,
            fb_left: 0.0,
            fb_right: 0.0,
            last_telemetry: BbdTelemetry::default(),
        };
        proc.refresh_filters();
        Ok(proc)
    }

    pub fn default_48k() -> Self {
        let cfg = BbdChorusConfig::mode_i(48_000.0);
        let sr = cfg.sample_rate_hz;
        let mut proc = Self {
            config: cfg,
            delay_left: BbdDelayLine::new(),
            delay_right: BbdDelayLine::new(),
            pre_hp_left: OnePoleFilter::new(),
            pre_hp_right: OnePoleFilter::new(),
            de_lp_left: OnePoleFilter::new(),
            de_lp_right: OnePoleFilter::new(),
            anti_alias_left: BiquadLowpass::new(),
            anti_alias_right: BiquadLowpass::new(),
            recon_left: BiquadLowpass::new(),
            recon_right: BiquadLowpass::new(),
            dc_block_left: OnePoleFilter::new(),
            dc_block_right: OnePoleFilter::new(),
            compander_left: BbdCompander::new(sr),
            compander_right: BbdCompander::new(sr),
            noise_left: ClockNoisePrng::new(0x51A7_9B31),
            noise_right: ClockNoisePrng::new(0xA7C3_24E9),
            lfo_phase: 0.0,
            fb_left: 0.0,
            fb_right: 0.0,
            last_telemetry: BbdTelemetry::default(),
        };
        proc.refresh_filters();
        proc
    }

    pub fn set_config(&mut self, config: BbdChorusConfig) -> Result<(), BbdChorusError> {
        config.validate()?;
        let rate_changed = abs_f32(self.config.sample_rate_hz - config.sample_rate_hz) > 0.5;
        self.config = config;
        if rate_changed {
            self.compander_left.set_sample_rate(config.sample_rate_hz);
            self.compander_right.set_sample_rate(config.sample_rate_hz);
        }
        self.refresh_filters();
        Ok(())
    }

    pub fn config(&self) -> BbdChorusConfig {
        self.config
    }

    pub fn telemetry(&self) -> BbdTelemetry {
        self.last_telemetry
    }

    pub fn estimate_latency_frames(&self) -> usize {
        let samples = self.config.base_delay_ms * 0.001 * self.config.sample_rate_hz;
        let clamped = clamp_f32(samples, 1.0, (MAX_DELAY_SAMPLES - 4) as f32);
        clamped as usize
    }

    pub fn reset(&mut self) {
        self.delay_left.reset();
        self.delay_right.reset();
        self.pre_hp_left.reset();
        self.pre_hp_right.reset();
        self.de_lp_left.reset();
        self.de_lp_right.reset();
        self.anti_alias_left.reset();
        self.anti_alias_right.reset();
        self.recon_left.reset();
        self.recon_right.reset();
        self.dc_block_left.reset();
        self.dc_block_right.reset();
        self.compander_left.reset();
        self.compander_right.reset();
        self.noise_left.reset(0x51A7_9B31);
        self.noise_right.reset(0xA7C3_24E9);
        self.lfo_phase = 0.0;
        self.fb_left = 0.0;
        self.fb_right = 0.0;
        self.last_telemetry = BbdTelemetry::default();
    }

    fn refresh_filters(&mut self) {
        let sr = self.config.sample_rate_hz;
        let tone = self.config.tone_hz;
        let emph_freq = 1600.0 + (1.0 - self.config.pre_emphasis) * 2800.0;
        self.pre_hp_left.set_cutoff(emph_freq, sr);
        self.pre_hp_right.set_cutoff(emph_freq, sr);
        self.de_lp_left.set_cutoff(emph_freq, sr);
        self.de_lp_right.set_cutoff(emph_freq, sr);
        self.anti_alias_left.set_cutoff(tone * 1.12, sr, 0.707);
        self.anti_alias_right.set_cutoff(tone * 1.12, sr, 0.707);
        self.recon_left.set_cutoff(tone, sr, 0.78);
        self.recon_right.set_cutoff(tone, sr, 0.78);
        self.dc_block_left.set_cutoff(18.0, sr);
        self.dc_block_right.set_cutoff(18.0, sr);
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let mut sanitized = 0_u64;
        let in_l = sanitize_sample(left, &mut sanitized);
        let in_r = sanitize_sample(right, &mut sanitized);

        let peak_in = max_f32(abs_f32(in_l), abs_f32(in_r));
        if self.config.bypass {
            self.last_telemetry = BbdTelemetry {
                peak_in,
                peak_out: peak_in,
                wet_rms: 0.0,
                lfo_left: 0.0,
                lfo_right: 0.0,
                delay_ms_left: self.config.base_delay_ms,
                delay_ms_right: self.config.base_delay_ms,
                clock_hz_left: bbd_clock_hz(self.config.bbd_stages, self.config.base_delay_ms),
                clock_hz_right: bbd_clock_hz(self.config.bbd_stages, self.config.base_delay_ms),
                clipped_samples: 0,
                nan_sanitized_count: self.last_telemetry.nan_sanitized_count + sanitized,
                processed_frames: self.last_telemetry.processed_frames + 1,
            };
            return (in_l, in_r);
        }

        let sr = self.config.sample_rate_hz;
        let phase_l = self.lfo_phase;
        let phase_offset = self.config.stereo_phase_deg / 360.0;
        let phase_r = wrap_unit(phase_l + phase_offset);

        let lfo_l = rounded_triangle_lfo(phase_l);
        let lfo_r = rounded_triangle_lfo(phase_r);

        self.lfo_phase = wrap_unit(phase_l + self.config.rate_hz / sr);

        let mod_span_ms = match self.config.mode {
            BbdChorusMode::ModeI => 2.2,
            BbdChorusMode::ModeIi => 4.2,
            BbdChorusMode::Dimension => 3.4,
            BbdChorusMode::Vibrato => 3.0,
            BbdChorusMode::Custom => 3.6,
        };
        let depth_ms = self.config.depth * mod_span_ms;
        let delay_ms_l = clamp_f32(self.config.base_delay_ms + lfo_l * depth_ms, 0.4, 30.0);
        let delay_ms_r = clamp_f32(self.config.base_delay_ms + lfo_r * depth_ms, 0.4, 30.0);

        let delay_samp_l = delay_ms_l * 0.001 * sr;
        let delay_samp_r = delay_ms_r * 0.001 * sr;

        let drive_gain = 1.0 + self.config.drive * 2.2;
        let emph = self.config.pre_emphasis * 0.45;

        let pre_l = in_l + self.pre_hp_left.process_hp(in_l) * emph;
        let pre_r = in_r + self.pre_hp_right.process_hp(in_r) * emph;

        let (comp_l, env_l) = self.compander_left.compress(pre_l);
        let (comp_r, env_r) = self.compander_right.compress(pre_r);

        let sat_l = soft_clip_drive(comp_l + self.fb_left * self.config.feedback, drive_gain);
        let sat_r = soft_clip_drive(comp_r + self.fb_right * self.config.feedback, drive_gain);

        let aa_l = self.anti_alias_left.process(sat_l);
        let aa_r = self.anti_alias_right.process(sat_r);

        self.delay_left.push(aa_l);
        self.delay_right.push(aa_r);

        let noise_scale = self.config.clock_noise_amount;
        let raw_wet_l = self.delay_left.read_hermite(delay_samp_l)
            + self.noise_left.next_bipolar() * noise_scale;
        let raw_wet_r = self.delay_right.read_hermite(delay_samp_r)
            + self.noise_right.next_bipolar() * noise_scale;

        let recon_l = self.recon_left.process(raw_wet_l);
        let recon_r = self.recon_right.process(raw_wet_r);

        let exp_l = self.compander_left.expand(recon_l, env_l);
        let exp_r = self.compander_right.expand(recon_r, env_r);

        let de_mix = self.config.pre_emphasis * 0.35;
        let de_l = exp_l * (1.0 - de_mix) + self.de_lp_left.process_lp(exp_l) * de_mix;
        let de_r = exp_r * (1.0 - de_mix) + self.de_lp_right.process_lp(exp_r) * de_mix;

        let wet_l = self.dc_block_left.process_hp(de_l);
        let wet_r = self.dc_block_right.process_hp(de_r);

        let (shaped_l, shaped_r) = match self.config.mode {
            BbdChorusMode::Dimension => (wet_l - wet_r * 0.28, wet_r - wet_l * 0.28),
            _ => (wet_l, wet_r),
        };

        self.fb_left = clamp_f32(shaped_l, -1.5, 1.5);
        self.fb_right = clamp_f32(shaped_r, -1.5, 1.5);

        let mix = self.config.mix;
        let dry_gain = if matches!(self.config.mode, BbdChorusMode::Vibrato) {
            1.0 - mix
        } else {
            cos_unit_f32(mix * 0.25)
        };
        let wet_gain = if matches!(self.config.mode, BbdChorusMode::Vibrato) {
            mix
        } else {
            sin_unit_f32(mix * 0.25)
        };

        let mut out_l = in_l * dry_gain + shaped_l * wet_gain;
        let mut out_r = in_r * dry_gain + shaped_r * wet_gain;

        let mut clipped = 0_u64;
        if abs_f32(out_l) > 1.0 {
            out_l = tanh_fast_f32(out_l);
            clipped += 1;
        }
        if abs_f32(out_r) > 1.0 {
            out_r = tanh_fast_f32(out_r);
            clipped += 1;
        }

        let peak_out = max_f32(abs_f32(out_l), abs_f32(out_r));
        let wet_energy = 0.5 * (shaped_l * shaped_l + shaped_r * shaped_r);
        self.last_telemetry = BbdTelemetry {
            peak_in,
            peak_out,
            wet_rms: sqrt_f32(wet_energy),
            lfo_left: lfo_l,
            lfo_right: lfo_r,
            delay_ms_left: delay_ms_l,
            delay_ms_right: delay_ms_r,
            clock_hz_left: bbd_clock_hz(self.config.bbd_stages, delay_ms_l),
            clock_hz_right: bbd_clock_hz(self.config.bbd_stages, delay_ms_r),
            clipped_samples: self.last_telemetry.clipped_samples + clipped,
            nan_sanitized_count: self.last_telemetry.nan_sanitized_count + sanitized,
            processed_frames: self.last_telemetry.processed_frames + 1,
        };

        (flush_denormal(out_l), flush_denormal(out_r))
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<BbdTelemetry, BbdChorusError> {
        if left.len() != right.len() {
            return Err(BbdChorusError::MismatchedChannelLengths);
        }
        if left.is_empty() {
            return Err(BbdChorusError::EmptyBuffer);
        }
        let mut block_peak_in = 0.0_f32;
        let mut block_peak_out = 0.0_f32;
        let mut wet_sum_sq = 0.0_f32;
        for (l_slot, r_slot) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample(*l_slot, *r_slot);
            *l_slot = out_l;
            *r_slot = out_r;
            let t = self.last_telemetry;
            block_peak_in = max_f32(block_peak_in, t.peak_in);
            block_peak_out = max_f32(block_peak_out, t.peak_out);
            wet_sum_sq += t.wet_rms * t.wet_rms;
        }
        let mut summary = self.last_telemetry;
        summary.peak_in = block_peak_in;
        summary.peak_out = block_peak_out;
        summary.wet_rms = sqrt_f32(wet_sum_sq / left.len() as f32);
        Ok(summary)
    }

    pub fn process_interleaved_in_place(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<BbdTelemetry, BbdChorusError> {
        if buffer.is_empty() {
            return Err(BbdChorusError::EmptyBuffer);
        }
        if !buffer.len().is_multiple_of(2) {
            return Err(BbdChorusError::OddInterleavedLength);
        }
        let mut block_peak_in = 0.0_f32;
        let mut block_peak_out = 0.0_f32;
        let mut wet_sum_sq = 0.0_f32;
        let frames = buffer.len() / 2;
        for frame in buffer.chunks_exact_mut(2) {
            let (out_l, out_r) = self.process_sample(frame[0], frame[1]);
            frame[0] = out_l;
            frame[1] = out_r;
            let t = self.last_telemetry;
            block_peak_in = max_f32(block_peak_in, t.peak_in);
            block_peak_out = max_f32(block_peak_out, t.peak_out);
            wet_sum_sq += t.wet_rms * t.wet_rms;
        }
        let mut summary = self.last_telemetry;
        summary.peak_in = block_peak_in;
        summary.peak_out = block_peak_out;
        summary.wet_rms = sqrt_f32(wet_sum_sq / frames as f32);
        Ok(summary)
    }
}

fn bbd_clock_hz(stages: u16, delay_ms: f32) -> f32 {
    let d_sec = max_f32(delay_ms * 0.001, 0.0001);
    (stages as f32) / (2.0 * d_sec)
}

fn sanitize_sample(x: f32, counter: &mut u64) -> f32 {
    if x.is_finite() {
        flush_denormal(x)
    } else {
        *counter += 1;
        0.0
    }
}

fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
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

fn wrap_unit(x: f32) -> f32 {
    let mut y = x;
    while y >= 1.0 {
        y -= 1.0;
    }
    while y < 0.0 {
        y += 1.0;
    }
    y
}

fn sin_unit_f32(phase: f32) -> f32 {
    let p = wrap_unit(phase);
    let (quad, sign) = if p < 0.25 {
        (p, 1.0)
    } else if p < 0.5 {
        (0.5 - p, 1.0)
    } else if p < 0.75 {
        (p - 0.5, -1.0)
    } else {
        (1.0 - p, -1.0)
    };
    let x = quad * TAU;
    let x2 = x * x;
    let poly = x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 / 5040.0)));
    clamp_f32(poly * sign, -1.0, 1.0)
}

fn cos_unit_f32(phase: f32) -> f32 {
    sin_unit_f32(phase + 0.25)
}

fn rounded_triangle_lfo(phase: f32) -> f32 {
    let p = wrap_unit(phase);
    let tri = if p < 0.25 {
        p * 4.0
    } else if p < 0.75 {
        2.0 - p * 4.0
    } else {
        p * 4.0 - 4.0
    };
    let sine = sin_unit_f32(p);
    0.62 * tri + 0.38 * sine
}

fn tanh_fast_f32(x: f32) -> f32 {
    if x >= 3.0 {
        return 1.0;
    }
    if x <= -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    clamp_f32(x * (27.0 + x2) / (27.0 + 9.0 * x2), -1.0, 1.0)
}

fn soft_clip_drive(x: f32, drive_gain: f32) -> f32 {
    let scaled = x * drive_gain;
    tanh_fast_f32(scaled) / max_f32(tanh_fast_f32(drive_gain), 0.25)
}

fn exp_neg_f32(x: f32) -> f32 {
    if x <= 0.0 {
        return 1.0;
    }
    if x >= 16.0 {
        return 0.0;
    }
    let mut reduced = x;
    let mut squarings = 0_u32;
    while reduced > 0.25 && squarings < 12 {
        reduced *= 0.5;
        squarings += 1;
    }
    let mut y = 1.0 - reduced + 0.5 * reduced * reduced - (reduced * reduced * reduced) / 6.0;
    let mut i = 0_u32;
    while i < squarings {
        y *= y;
        i += 1;
    }
    clamp_f32(y, 0.0, 1.0)
}

fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0_u32;
    while i < 8 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

#[cfg(test)]
mod tests;
