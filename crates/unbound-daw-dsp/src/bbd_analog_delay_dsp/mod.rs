use core::error::Error;
use core::f32::consts::{FRAC_PI_2, PI, TAU};
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 8_192;
const RING_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MAX_SAFE_DELAY_CELLS: f32 = 8_184.0;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_DELAY_MS: f32 = 1.0;
const MAX_DELAY_MS: f32 = 1_200.0;
const MAX_FEEDBACK: f32 = 1.15;
const MAX_MOD_RATE_HZ: f32 = 8.0;
const MAX_MOD_DEPTH_MS: f32 = 12.0;
const MIN_TONE_CUTOFF_HZ: f32 = 400.0;
const MAX_TONE_CUTOFF_HZ: f32 = 12_000.0;
const MIN_DRIVE: f32 = 0.5;
const MAX_DRIVE: f32 = 4.0;
const MAX_CLOCK_NOISE: f32 = 0.05;
const DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum BbdDelayError {
    InvalidSampleRate,
    InvalidDelayTimeLeft,
    InvalidDelayTimeRight,
    InvalidFeedback,
    InvalidCrossFeed,
    InvalidWetMix,
    InvalidModRate,
    InvalidModDepth,
    InvalidToneCutoff,
    InvalidCompanderAmount,
    InvalidClockNoiseLevel,
    InvalidDrive,
    BufferLengthMismatch,
    InterleavedBufferOddLength,
}

impl BbdDelayError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 192000 Hz 之间且为有限值",
            Self::InvalidDelayTimeLeft => {
                "左声道延迟时间无效，必须在 1 ms 到 1200 ms 之间且为有限值"
            }
            Self::InvalidDelayTimeRight => {
                "右声道延迟时间无效，必须在 1 ms 到 1200 ms 之间且为有限值"
            }
            Self::InvalidFeedback => "反馈量无效，必须在 0.0 到 1.15 之间且为有限值",
            Self::InvalidCrossFeed => "交叉反馈量无效，必须在 0.0 到 1.0 之间且为有限值",
            Self::InvalidWetMix => "湿声混合比无效，必须在 0.0 到 1.0 之间且为有限值",
            Self::InvalidModRate => "调制速率无效，必须在 0.0 到 8.0 Hz 之间且为有限值",
            Self::InvalidModDepth => "调制深度无效，必须在 0.0 到 12.0 ms 之间且为有限值",
            Self::InvalidToneCutoff => {
                "音色低通截止频率无效，必须在 400 Hz 到 12000 Hz 之间且为有限值"
            }
            Self::InvalidCompanderAmount => "压扩强度无效，必须在 0.0 到 1.0 之间且为有限值",
            Self::InvalidClockNoiseLevel => "时钟底噪电平无效，必须在 0.0 到 0.05 之间且为有限值",
            Self::InvalidDrive => "模拟饱和驱动无效，必须在 0.5 到 4.0 之间且为有限值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
            Self::InterleavedBufferOddLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for BbdDelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for BbdDelayError {}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum BbdDelayMode {
    Stereo,
    PingPong,
    CrossFeedback,
    MonoSum,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum BbdChipPreset {
    Mn3005Warm,
    Mn3207Bright,
    Sad1024Gritty,
}

impl BbdChipPreset {
    fn tone_scale(self) -> f32 {
        match self {
            Self::Mn3005Warm => 0.78,
            Self::Mn3207Bright => 1.0,
            Self::Sad1024Gritty => 0.65,
        }
    }

    fn drive_scale(self) -> f32 {
        match self {
            Self::Mn3005Warm => 1.15,
            Self::Mn3207Bright => 0.92,
            Self::Sad1024Gritty => 1.45,
        }
    }

    fn noise_scale(self) -> f32 {
        match self {
            Self::Mn3005Warm => 0.85,
            Self::Mn3207Bright => 0.6,
            Self::Sad1024Gritty => 1.8,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BbdDelayConfig {
    pub sample_rate_hz: f32,
    pub delay_time_ms_l: f32,
    pub delay_time_ms_r: f32,
    pub feedback: f32,
    pub cross_feed: f32,
    pub wet_mix: f32,
    pub mod_rate_hz: f32,
    pub mod_depth_ms: f32,
    pub tone_cutoff_hz: f32,
    pub compander_amount: f32,
    pub clock_noise_level: f32,
    pub drive: f32,
    pub mode: BbdDelayMode,
    pub chip: BbdChipPreset,
}

impl Default for BbdDelayConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            delay_time_ms_l: 320.0,
            delay_time_ms_r: 480.0,
            feedback: 0.42,
            cross_feed: 0.15,
            wet_mix: 0.35,
            mod_rate_hz: 0.65,
            mod_depth_ms: 1.8,
            tone_cutoff_hz: 2_800.0,
            compander_amount: 0.6,
            clock_noise_level: 0.0005,
            drive: 1.25,
            mode: BbdDelayMode::Stereo,
            chip: BbdChipPreset::Mn3005Warm,
        }
    }
}

impl BbdDelayConfig {
    pub fn validate(&self) -> Result<(), BbdDelayError> {
        if !is_in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(BbdDelayError::InvalidSampleRate);
        }
        if !is_in_range(self.delay_time_ms_l, MIN_DELAY_MS, MAX_DELAY_MS) {
            return Err(BbdDelayError::InvalidDelayTimeLeft);
        }
        if !is_in_range(self.delay_time_ms_r, MIN_DELAY_MS, MAX_DELAY_MS) {
            return Err(BbdDelayError::InvalidDelayTimeRight);
        }
        if !is_in_range(self.feedback, 0.0, MAX_FEEDBACK) {
            return Err(BbdDelayError::InvalidFeedback);
        }
        if !is_in_range(self.cross_feed, 0.0, 1.0) {
            return Err(BbdDelayError::InvalidCrossFeed);
        }
        if !is_in_range(self.wet_mix, 0.0, 1.0) {
            return Err(BbdDelayError::InvalidWetMix);
        }
        if !is_in_range(self.mod_rate_hz, 0.0, MAX_MOD_RATE_HZ) {
            return Err(BbdDelayError::InvalidModRate);
        }
        if !is_in_range(self.mod_depth_ms, 0.0, MAX_MOD_DEPTH_MS) {
            return Err(BbdDelayError::InvalidModDepth);
        }
        if !is_in_range(self.tone_cutoff_hz, MIN_TONE_CUTOFF_HZ, MAX_TONE_CUTOFF_HZ) {
            return Err(BbdDelayError::InvalidToneCutoff);
        }
        if !is_in_range(self.compander_amount, 0.0, 1.0) {
            return Err(BbdDelayError::InvalidCompanderAmount);
        }
        if !is_in_range(self.clock_noise_level, 0.0, MAX_CLOCK_NOISE) {
            return Err(BbdDelayError::InvalidClockNoiseLevel);
        }
        if !is_in_range(self.drive, MIN_DRIVE, MAX_DRIVE) {
            return Err(BbdDelayError::InvalidDrive);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BbdDelayTelemetry {
    pub peak_in_l: f32,
    pub peak_in_r: f32,
    pub peak_out_l: f32,
    pub peak_out_r: f32,
    pub compander_gain_l: f32,
    pub compander_gain_r: f32,
    pub effective_clock_hz_l: f32,
    pub effective_clock_hz_r: f32,
    pub lfo_phase_l: f32,
    pub lfo_phase_r: f32,
    pub clipped_samples: u64,
}

impl Default for BbdDelayTelemetry {
    fn default() -> Self {
        Self {
            peak_in_l: 0.0,
            peak_in_r: 0.0,
            peak_out_l: 0.0,
            peak_out_r: 0.0,
            compander_gain_l: 1.0,
            compander_gain_r: 1.0,
            effective_clock_hz_l: 48_000.0,
            effective_clock_hz_r: 48_000.0,
            lfo_phase_l: 0.0,
            lfo_phase_r: 0.25,
            clipped_samples: 0,
        }
    }
}

#[derive(Copy, Clone)]
struct BbdLineParams {
    sample_rate_hz: f32,
    tone_coeff: f32,
    compander_amount: f32,
    clock_noise_level: f32,
    drive: f32,
    comp_attack_coeff: f32,
    comp_release_coeff: f32,
    dc_coeff: f32,
}

struct BbdLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
    clock_accum: f32,
    anti_alias_state: f32,
    recon_state: f32,
    dc_prev_in: f32,
    dc_prev_out: f32,
    comp_env: f32,
    exp_env: f32,
    noise_state: u32,
    last_comp_gain: f32,
    last_clock_hz: f32,
    clipped_samples: u64,
}

impl BbdLine {
    fn new(noise_seed: u32, sample_rate_hz: f32) -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
            clock_accum: 1.0,
            anti_alias_state: 0.0,
            recon_state: 0.0,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            comp_env: 0.0,
            exp_env: 0.0,
            noise_state: if noise_seed == 0 {
                0x9E37_79B9
            } else {
                noise_seed
            },
            last_comp_gain: 1.0,
            last_clock_hz: sample_rate_hz,
            clipped_samples: 0,
        }
    }

    fn reset(&mut self, sample_rate_hz: f32) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_pos = 0;
        self.clock_accum = 1.0;
        self.anti_alias_state = 0.0;
        self.recon_state = 0.0;
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
        self.comp_env = 0.0;
        self.exp_env = 0.0;
        self.last_comp_gain = 1.0;
        self.last_clock_hz = sample_rate_hz;
        self.clipped_samples = 0;
    }

    fn next_noise(&mut self) -> f32 {
        let mut x = self.noise_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.noise_state = x;
        let normalized = (x as f32) * (1.0 / 4_294_967_295.0);
        normalized * 2.0 - 1.0
    }

    fn read_hermite(&self, delay_cells: f32) -> f32 {
        let clamped_delay = clamp_f32(delay_cells, 1.0, MAX_SAFE_DELAY_CELLS);
        let newest_index = ((self.write_pos + MAX_DELAY_SAMPLES - 1) & RING_MASK) as f32;
        let mut read_pos = newest_index - clamped_delay;
        while read_pos < 0.0 {
            read_pos += MAX_DELAY_SAMPLES as f32;
        }
        while read_pos >= MAX_DELAY_SAMPLES as f32 {
            read_pos -= MAX_DELAY_SAMPLES as f32;
        }

        let i1 = read_pos as usize & RING_MASK;
        let frac = read_pos - (i1 as f32);
        let i0 = (i1 + MAX_DELAY_SAMPLES - 1) & RING_MASK;
        let i2 = (i1 + 1) & RING_MASK;
        let i3 = (i1 + 2) & RING_MASK;

        let y0 = self.buffer[i0];
        let y1 = self.buffer[i1];
        let y2 = self.buffer[i2];
        let y3 = self.buffer[i3];

        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);

        sanitize_sample(((c3 * frac + c2) * frac + c1) * frac + c0)
    }

    fn tick(&mut self, input: f32, delay_ms: f32, params: &BbdLineParams) -> f32 {
        let safe_in = sanitize_sample(input);

        let in_abs = abs_f32(safe_in);
        let c_coeff = if in_abs > self.comp_env {
            params.comp_attack_coeff
        } else {
            params.comp_release_coeff
        };
        self.comp_env = sanitize_sample(self.comp_env + c_coeff * (in_abs - self.comp_env));
        let comp_gain = 1.0 / (1.0 + params.compander_amount * 2.5 * self.comp_env);
        let compressed = safe_in * comp_gain;
        self.last_comp_gain = comp_gain;

        let driven = compressed * params.drive;
        if abs_f32(driven) > 1.25 {
            self.clipped_samples = self.clipped_samples.saturating_add(1);
        }
        let saturated = soft_clip_tanh(driven) / (1.0 + 0.15 * (params.drive - 0.5));

        self.anti_alias_state = sanitize_sample(
            self.anti_alias_state + params.tone_coeff * (saturated - self.anti_alias_state),
        );

        let delay_samples = clamp_f32(
            delay_ms * 0.001 * params.sample_rate_hz,
            1.0,
            MAX_DELAY_MS * 0.001 * params.sample_rate_hz,
        );
        let decim = if delay_samples > MAX_SAFE_DELAY_CELLS {
            delay_samples / MAX_SAFE_DELAY_CELLS
        } else {
            1.0
        };
        self.last_clock_hz = params.sample_rate_hz / decim;

        if self.clock_accum >= 1.0 {
            self.clock_accum -= 1.0;
            if self.clock_accum > 1.0 {
                self.clock_accum = 0.0;
            }
            self.buffer[self.write_pos] = self.anti_alias_state;
            self.write_pos = (self.write_pos + 1) & RING_MASK;
        }

        let ring_delay_cells = clamp_f32(
            delay_samples / decim - self.clock_accum,
            1.0,
            MAX_SAFE_DELAY_CELLS,
        );
        let delayed = self.read_hermite(ring_delay_cells);

        self.clock_accum += 1.0 / decim;

        let clock_noise = if params.clock_noise_level > 0.0 {
            self.next_noise() * params.clock_noise_level
        } else {
            0.0
        };

        self.recon_state = sanitize_sample(
            self.recon_state + params.tone_coeff * ((delayed + clock_noise) - self.recon_state),
        );

        let r_abs = abs_f32(self.recon_state);
        let e_coeff = if r_abs > self.exp_env {
            params.comp_attack_coeff
        } else {
            params.comp_release_coeff
        };
        self.exp_env = sanitize_sample(self.exp_env + e_coeff * (r_abs - self.exp_env));
        let exp_gain = clamp_f32(1.0 + params.compander_amount * 2.5 * self.exp_env, 1.0, 2.2);
        let expanded = self.recon_state * exp_gain;

        let dc_out = expanded - self.dc_prev_in + params.dc_coeff * self.dc_prev_out;
        self.dc_prev_in = expanded;
        self.dc_prev_out = sanitize_sample(dc_out);

        soft_clip_tanh(self.dc_prev_out * 1.05)
    }
}

pub struct BbdAnalogDelay {
    config: BbdDelayConfig,
    line_l: BbdLine,
    line_r: BbdLine,
    fb_l: f32,
    fb_r: f32,
    lfo_phase_l: f32,
    lfo_phase_r: f32,
    line_params: BbdLineParams,
    telemetry: BbdDelayTelemetry,
}

impl BbdAnalogDelay {
    pub fn new(config: BbdDelayConfig) -> Result<Self, BbdDelayError> {
        config.validate()?;
        let line_params = BbdLineParams {
            sample_rate_hz: config.sample_rate_hz,
            tone_coeff: 0.2,
            compander_amount: config.compander_amount,
            clock_noise_level: 0.0,
            drive: 1.0,
            comp_attack_coeff: 0.01,
            comp_release_coeff: 0.0005,
            dc_coeff: 0.995,
        };
        let mut engine = Self {
            config,
            line_l: BbdLine::new(0xA511_E9B3, config.sample_rate_hz),
            line_r: BbdLine::new(0x63D8_3595, config.sample_rate_hz),
            fb_l: 0.0,
            fb_r: 0.0,
            lfo_phase_l: 0.0,
            lfo_phase_r: 0.25,
            line_params,
            telemetry: BbdDelayTelemetry::default(),
        };
        engine.recompute_coefficients();
        Ok(engine)
    }

    pub fn set_config(&mut self, config: BbdDelayConfig) -> Result<(), BbdDelayError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn config(&self) -> BbdDelayConfig {
        self.config
    }

    pub fn telemetry(&self) -> BbdDelayTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.line_l.reset(self.config.sample_rate_hz);
        self.line_r.reset(self.config.sample_rate_hz);
        self.fb_l = 0.0;
        self.fb_r = 0.0;
        self.lfo_phase_l = 0.0;
        self.lfo_phase_r = 0.25;
        self.telemetry = BbdDelayTelemetry {
            effective_clock_hz_l: self.config.sample_rate_hz,
            effective_clock_hz_r: self.config.sample_rate_hz,
            lfo_phase_l: 0.0,
            lfo_phase_r: 0.25,
            ..BbdDelayTelemetry::default()
        };
    }

    fn recompute_coefficients(&mut self) {
        let sr = self.config.sample_rate_hz;
        let scaled_cutoff = clamp_f32(
            self.config.tone_cutoff_hz * self.config.chip.tone_scale(),
            200.0,
            sr * 0.45,
        );
        self.line_params = BbdLineParams {
            sample_rate_hz: sr,
            tone_coeff: one_pole_coeff(scaled_cutoff, sr),
            compander_amount: self.config.compander_amount,
            clock_noise_level: self.config.clock_noise_level * self.config.chip.noise_scale(),
            drive: clamp_f32(self.config.drive * self.config.chip.drive_scale(), 0.4, 5.5),
            comp_attack_coeff: one_pole_coeff(180.0, sr),
            comp_release_coeff: one_pole_coeff(12.0, sr),
            dc_coeff: clamp_f32(exp_neg(TAU * 12.0 / sr), 0.90, 0.9999),
        };
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);

        let (drive_in_l, drive_in_r) = match self.config.mode {
            BbdDelayMode::MonoSum => {
                let mono = 0.5 * (in_l + in_r);
                (mono, mono)
            }
            BbdDelayMode::PingPong => {
                let mono = 0.5 * (in_l + in_r);
                (mono, 0.0)
            }
            BbdDelayMode::Stereo | BbdDelayMode::CrossFeedback => (in_l, in_r),
        };

        let fb = self.config.feedback;
        let xf = self.config.cross_feed;
        let (feed_l, feed_r) = match self.config.mode {
            BbdDelayMode::Stereo | BbdDelayMode::MonoSum => {
                let self_gain = fb * (1.0 - xf);
                let cross_gain = fb * xf;
                (
                    drive_in_l + self.fb_l * self_gain + self.fb_r * cross_gain,
                    drive_in_r + self.fb_r * self_gain + self.fb_l * cross_gain,
                )
            }
            BbdDelayMode::PingPong => (drive_in_l + self.fb_r * fb, self.fb_l * fb),
            BbdDelayMode::CrossFeedback => {
                let mix = clamp_f32(0.5 + 0.5 * xf, 0.0, 1.0);
                (
                    drive_in_l + self.fb_l * fb * (1.0 - mix) + self.fb_r * fb * mix,
                    drive_in_r + self.fb_r * fb * (1.0 - mix) + self.fb_l * fb * mix,
                )
            }
        };

        let lfo_l = sin_turns(self.lfo_phase_l);
        let lfo_r = sin_turns(self.lfo_phase_r);
        let phase_inc = self.config.mod_rate_hz / self.config.sample_rate_hz;
        self.lfo_phase_l = wrap_unit(self.lfo_phase_l + phase_inc);
        self.lfo_phase_r = wrap_unit(self.lfo_phase_r + phase_inc);

        let delay_l = clamp_f32(
            self.config.delay_time_ms_l + lfo_l * self.config.mod_depth_ms,
            MIN_DELAY_MS,
            MAX_DELAY_MS,
        );
        let delay_r = clamp_f32(
            self.config.delay_time_ms_r + lfo_r * self.config.mod_depth_ms,
            MIN_DELAY_MS,
            MAX_DELAY_MS,
        );

        let wet_l = self.line_l.tick(feed_l, delay_l, &self.line_params);
        let wet_r = self.line_r.tick(feed_r, delay_r, &self.line_params);

        self.fb_l = wet_l;
        self.fb_r = wet_r;

        let wet = self.config.wet_mix;
        let dry = 1.0 - wet;
        let out_l = sanitize_sample(in_l * dry + wet_l * wet);
        let out_r = sanitize_sample(in_r * dry + wet_r * wet);

        self.telemetry.peak_in_l = max_f32(self.telemetry.peak_in_l * 0.999, abs_f32(in_l));
        self.telemetry.peak_in_r = max_f32(self.telemetry.peak_in_r * 0.999, abs_f32(in_r));
        self.telemetry.peak_out_l = max_f32(self.telemetry.peak_out_l * 0.999, abs_f32(out_l));
        self.telemetry.peak_out_r = max_f32(self.telemetry.peak_out_r * 0.999, abs_f32(out_r));
        self.telemetry.compander_gain_l = self.line_l.last_comp_gain;
        self.telemetry.compander_gain_r = self.line_r.last_comp_gain;
        self.telemetry.effective_clock_hz_l = self.line_l.last_clock_hz;
        self.telemetry.effective_clock_hz_r = self.line_r.last_clock_hz;
        self.telemetry.lfo_phase_l = self.lfo_phase_l;
        self.telemetry.lfo_phase_r = self.lfo_phase_r;
        self.telemetry.clipped_samples = self
            .line_l
            .clipped_samples
            .saturating_add(self.line_r.clipped_samples);

        (out_l, out_r)
    }

    pub fn process_buffer(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), BbdDelayError> {
        if left.len() != right.len() {
            return Err(BbdDelayError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved(&mut self, samples: &mut [f32]) -> Result<(), BbdDelayError> {
        if !samples.len().is_multiple_of(2) {
            return Err(BbdDelayError::InterleavedBufferOddLength);
        }
        for pair in samples.chunks_exact_mut(2) {
            let (out_l, out_r) = self.process_sample(pair[0], pair[1]);
            pair[0] = out_l;
            pair[1] = out_r;
        }
        Ok(())
    }
}

#[inline]
fn is_in_range(value: f32, lo: f32, hi: f32) -> bool {
    value.is_finite() && value >= lo && value <= hi
}

#[inline]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

#[inline]
fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

#[inline]
fn wrap_unit(x: f32) -> f32 {
    let mut v = x;
    while v >= 1.0 {
        v -= 1.0;
    }
    while v < 0.0 {
        v += 1.0;
    }
    v
}

#[inline]
fn sin_turns(phase_turns: f32) -> f32 {
    let wrapped = wrap_unit(phase_turns);
    let mut rad = (wrapped - 0.5) * TAU;
    if rad > FRAC_PI_2 {
        rad = PI - rad;
    } else if rad < -FRAC_PI_2 {
        rad = -PI - rad;
    }
    let r2 = rad * rad;
    rad * (1.0 - r2 * (1.0 / 6.0 - r2 * (1.0 / 120.0 - r2 * (1.0 / 5040.0))))
}

#[inline]
fn exp_neg(x: f32) -> f32 {
    let v = clamp_f32(x, 0.0, 20.0);
    1.0 / (1.0 + v + 0.5 * v * v + (1.0 / 6.0) * v * v * v)
}

#[inline]
fn one_pole_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let fc = clamp_f32(cutoff_hz, 20.0, sample_rate_hz * 0.45);
    let w = TAU * fc / sample_rate_hz;
    clamp_f32(1.0 - exp_neg(w), 0.0001, 0.9999)
}

#[inline]
fn soft_clip_tanh(x: f32) -> f32 {
    let s = sanitize_sample(x);
    let c = clamp_f32(s, -3.5, 3.5);
    let c2 = c * c;
    clamp_f32(c * (27.0 + c2) / (27.0 + 9.0 * c2), -1.0, 1.0)
}

#[cfg(test)]
mod tests;
