#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const BUFFER_LEN: usize = 8192;
const BUFFER_MASK: usize = BUFFER_LEN - 1;
const MIN_DELAY_SAMPLES: f64 = 4.0;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MIN_WINDOW_SAMPLES: usize = 64;
const MAX_WINDOW_SAMPLES: usize = 4096;
const MIN_SEMITONES: f64 = -24.0;
const MAX_SEMITONES: f64 = 24.0;
const MIN_CENTS: f64 = -100.0;
const MAX_CENTS: f64 = 100.0;
const MIN_FEEDBACK: f64 = -0.92;
const MAX_FEEDBACK: f64 = 0.92;
const MIN_OUTPUT_GAIN_DB: f64 = -60.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const MIN_SMOOTHING_MS: f64 = 0.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const MAX_STEREO_OFFSET: f64 = 0.5;
const SUBNORMAL_THRESHOLD_F32: f32 = 1.0e-20;
const SUBNORMAL_THRESHOLD_F64: f64 = 1.0e-30;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const LOG10_E: f64 = core::f64::consts::LOG10_E;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PitchShifterError {
    InvalidSampleRate,
    InvalidWindowSize,
    InvalidSemitones,
    InvalidCents,
    InvalidMix,
    InvalidFeedback,
    InvalidOutputGainDb,
    InvalidSmoothingMs,
    InvalidStereoOffset,
    InvalidHighCutHz,
    InvalidChannelCount,
    BufferLengthMismatch,
}

impl PitchShifterError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限数值且位于 8000 至 384000 赫兹之间",
            Self::InvalidWindowSize => "窗口长度无效，必须位于 64 至 4096 采样点之间",
            Self::InvalidSemitones => "移调半音数无效，必须为有限数值且位于 -24.0 至 24.0 半音之间",
            Self::InvalidCents => "微调音分无效，必须为有限数值且位于 -100.0 至 100.0 音分之间",
            Self::InvalidMix => "干湿比参数无效，必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidFeedback => "反馈系数无效，必须为有限数值且位于 -0.92 至 0.92 之间",
            Self::InvalidOutputGainDb => {
                "输出增益无效，必须为有限数值且位于 -60.0 至 24.0 分贝之间"
            }
            Self::InvalidSmoothingMs => {
                "参数平滑时间无效，必须为有限数值且位于 0.0 至 500.0 毫秒之间"
            }
            Self::InvalidStereoOffset => "立体声相位偏移无效，必须为有限数值且位于 0.0 至 0.5 之间",
            Self::InvalidHighCutHz => "反馈低通截止频率无效，必须为有限数值且低于奈奎斯特频率",
            Self::InvalidChannelCount => "声道数无效，必须位于 1 至 2 之间",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
        }
    }
}

impl fmt::Display for PitchShifterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for PitchShifterError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum InterpolationMode {
    Linear,
    #[default]
    CubicHermite,
    Lagrange4,
}

impl InterpolationMode {
    pub fn tag(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::CubicHermite => 1,
            Self::Lagrange4 => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WindowBlendMode {
    #[default]
    HannAmplitudeCola,
    HannSqrtPower,
    HannTukeyHybrid,
}

impl WindowBlendMode {
    pub fn tag(self) -> u8 {
        match self {
            Self::HannAmplitudeCola => 0,
            Self::HannSqrtPower => 1,
            Self::HannTukeyHybrid => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PitchShifterPreset {
    VocalDoubler,
    OctaveUp,
    OctaveDown,
    FifthHarmony,
    SubtleDetune,
    ShimmerFeedback,
}

impl PitchShifterPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::VocalDoubler => "人声加倍微移调",
            Self::OctaveUp => "高八度移调",
            Self::OctaveDown => "低八度移调",
            Self::FifthHarmony => "纯五度和声",
            Self::SubtleDetune => "轻微失谐立体声",
            Self::ShimmerFeedback => "泛音反馈微光",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchShifterConfig {
    pub sample_rate: f64,
    pub window_samples: usize,
    pub semitones: f64,
    pub cents: f64,
    pub mix: f64,
    pub feedback: f64,
    pub high_cut_hz: f64,
    pub output_gain_db: f64,
    pub smoothing_ms: f64,
    pub stereo_phase_offset: f64,
    pub interpolation: InterpolationMode,
    pub window_blend: WindowBlendMode,
    pub bypass: bool,
    pub soft_clip_feedback: bool,
}

impl Default for PitchShifterConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            window_samples: 1024,
            semitones: 0.0,
            cents: 0.0,
            mix: 1.0,
            feedback: 0.0,
            high_cut_hz: 12_000.0,
            output_gain_db: 0.0,
            smoothing_ms: 15.0,
            stereo_phase_offset: 0.0,
            interpolation: InterpolationMode::CubicHermite,
            window_blend: WindowBlendMode::HannAmplitudeCola,
            bypass: false,
            soft_clip_feedback: true,
        }
    }
}

impl PitchShifterConfig {
    pub fn validate(&self) -> Result<(), PitchShifterError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(PitchShifterError::InvalidSampleRate);
        }
        if self.window_samples < MIN_WINDOW_SAMPLES || self.window_samples > MAX_WINDOW_SAMPLES {
            return Err(PitchShifterError::InvalidWindowSize);
        }
        if !self.semitones.is_finite()
            || self.semitones < MIN_SEMITONES
            || self.semitones > MAX_SEMITONES
        {
            return Err(PitchShifterError::InvalidSemitones);
        }
        if !self.cents.is_finite() || self.cents < MIN_CENTS || self.cents > MAX_CENTS {
            return Err(PitchShifterError::InvalidCents);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(PitchShifterError::InvalidMix);
        }
        if !self.feedback.is_finite()
            || self.feedback < MIN_FEEDBACK
            || self.feedback > MAX_FEEDBACK
        {
            return Err(PitchShifterError::InvalidFeedback);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(PitchShifterError::InvalidOutputGainDb);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(PitchShifterError::InvalidSmoothingMs);
        }
        if !self.stereo_phase_offset.is_finite()
            || self.stereo_phase_offset < 0.0
            || self.stereo_phase_offset > MAX_STEREO_OFFSET
        {
            return Err(PitchShifterError::InvalidStereoOffset);
        }
        let nyquist = self.sample_rate * 0.5;
        if !self.high_cut_hz.is_finite() || self.high_cut_hz < 20.0 || self.high_cut_hz >= nyquist {
            return Err(PitchShifterError::InvalidHighCutHz);
        }
        Ok(())
    }

    pub fn total_semitones(&self) -> f64 {
        self.semitones + self.cents * 0.01
    }

    pub fn pitch_ratio(&self) -> f64 {
        pow2_f64(self.total_semitones() / 12.0)
    }

    pub fn phase_increment(&self) -> f64 {
        (1.0 - self.pitch_ratio()) / (self.window_samples as f64)
    }

    pub fn latency_samples(&self) -> usize {
        self.window_samples / 2 + (MIN_DELAY_SAMPLES as usize)
    }

    pub fn window_ms(&self) -> f64 {
        (self.window_samples as f64) * 1000.0 / self.sample_rate
    }

    pub fn latency_ms(&self) -> f64 {
        (self.latency_samples() as f64) * 1000.0 / self.sample_rate
    }

    pub fn with_preset(mut self, preset: PitchShifterPreset) -> Self {
        match preset {
            PitchShifterPreset::VocalDoubler => {
                self.window_samples = 1024;
                self.semitones = 0.0;
                self.cents = 14.0;
                self.mix = 0.45;
                self.feedback = 0.0;
                self.stereo_phase_offset = 0.25;
                self.interpolation = InterpolationMode::CubicHermite;
                self.window_blend = WindowBlendMode::HannAmplitudeCola;
            }
            PitchShifterPreset::OctaveUp => {
                self.window_samples = 1024;
                self.semitones = 12.0;
                self.cents = 0.0;
                self.mix = 0.65;
                self.feedback = 0.0;
                self.stereo_phase_offset = 0.0;
                self.interpolation = InterpolationMode::Lagrange4;
                self.window_blend = WindowBlendMode::HannAmplitudeCola;
            }
            PitchShifterPreset::OctaveDown => {
                self.window_samples = 2048;
                self.semitones = -12.0;
                self.cents = 0.0;
                self.mix = 0.65;
                self.feedback = 0.0;
                self.stereo_phase_offset = 0.0;
                self.interpolation = InterpolationMode::CubicHermite;
                self.window_blend = WindowBlendMode::HannAmplitudeCola;
            }
            PitchShifterPreset::FifthHarmony => {
                self.window_samples = 1536;
                self.semitones = 7.0;
                self.cents = 0.0;
                self.mix = 0.5;
                self.feedback = 0.0;
                self.stereo_phase_offset = 0.125;
                self.interpolation = InterpolationMode::CubicHermite;
                self.window_blend = WindowBlendMode::HannSqrtPower;
            }
            PitchShifterPreset::SubtleDetune => {
                self.window_samples = 768;
                self.semitones = 0.0;
                self.cents = 8.0;
                self.mix = 0.5;
                self.feedback = 0.0;
                self.stereo_phase_offset = 0.375;
                self.interpolation = InterpolationMode::CubicHermite;
                self.window_blend = WindowBlendMode::HannTukeyHybrid;
            }
            PitchShifterPreset::ShimmerFeedback => {
                self.window_samples = 2048;
                self.semitones = 12.0;
                self.cents = 5.0;
                self.mix = 0.55;
                self.feedback = 0.48;
                self.high_cut_hz = 7500.0;
                self.stereo_phase_offset = 0.25;
                self.soft_clip_feedback = true;
                self.interpolation = InterpolationMode::CubicHermite;
                self.window_blend = WindowBlendMode::HannAmplitudeCola;
            }
        }
        self
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_u64(h, self.sample_rate.to_bits());
        h = fnv_u64(h, self.window_samples as u64);
        h = fnv_u64(h, self.semitones.to_bits());
        h = fnv_u64(h, self.cents.to_bits());
        h = fnv_u64(h, self.mix.to_bits());
        h = fnv_u64(h, self.feedback.to_bits());
        h = fnv_u64(h, self.high_cut_hz.to_bits());
        h = fnv_u64(h, self.output_gain_db.to_bits());
        h = fnv_u64(h, self.smoothing_ms.to_bits());
        h = fnv_u64(h, self.stereo_phase_offset.to_bits());
        h = fnv_u8(h, self.interpolation.tag());
        h = fnv_u8(h, self.window_blend.tag());
        h = fnv_u8(h, u8::from(self.bypass));
        h = fnv_u8(h, u8::from(self.soft_clip_feedback));
        h
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct PitchShifterTelemetry {
    pub peak_in: f32,
    pub peak_out: f32,
    pub rms_out: f32,
    pub current_ratio: f64,
    pub tap0_phase: f64,
    pub tap1_phase: f64,
    pub window_gain_sum: f64,
    pub non_finite_sanitized_count: u64,
    pub processed_frames: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchShifterAudit {
    pub cola_max_error: f64,
    pub pitch_ratio: f64,
    pub window_ms: f64,
    pub latency_ms: f64,
    pub feedback_stable: bool,
    pub config_fingerprint: u64,
}

pub fn audit_config(config: &PitchShifterConfig) -> Result<PitchShifterAudit, PitchShifterError> {
    config.validate()?;
    let steps = 512usize;
    let mut max_err = 0.0f64;
    let mut i = 0usize;
    while i < steps {
        let p0 = (i as f64) / (steps as f64);
        let p1 = wrap_unit_f64(p0 + 0.5);
        let w0 = eval_window(p0, config.window_blend);
        let w1 = eval_window(p1, config.window_blend);
        let err = match config.window_blend {
            WindowBlendMode::HannAmplitudeCola => abs_f64((w0 + w1) - 1.0),
            WindowBlendMode::HannSqrtPower => abs_f64((w0 * w0 + w1 * w1) - 1.0),
            WindowBlendMode::HannTukeyHybrid => abs_f64((w0 + w1) - 1.0),
        };
        if err > max_err {
            max_err = err;
        }
        i += 1;
    }
    Ok(PitchShifterAudit {
        cola_max_error: max_err,
        pitch_ratio: config.pitch_ratio(),
        window_ms: config.window_ms(),
        latency_ms: config.latency_ms(),
        feedback_stable: abs_f64(config.feedback) < 0.99,
        config_fingerprint: config.fingerprint(),
    })
}

pub struct DualTapPitchShifterChannel {
    buffer: [f32; BUFFER_LEN],
    write_pos: usize,
    phase: f64,
    smooth_ratio: f64,
    smooth_mix: f64,
    smooth_feedback: f64,
    smooth_gain: f64,
    smooth_coeff: f64,
    damp_state: f64,
    damp_coeff: f64,
    dc_x1: f64,
    dc_y1: f64,
    dc_coeff: f64,
    last_wet: f64,
    peak_in: f32,
    peak_out: f32,
    energy_sum: f64,
    energy_count: u64,
    non_finite_count: u64,
    processed_frames: u64,
    last_window_sum: f64,
}

impl DualTapPitchShifterChannel {
    pub fn new(sample_rate: f64, initial_phase: f64) -> Self {
        let sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        Self {
            buffer: [0.0; BUFFER_LEN],
            write_pos: 0,
            phase: wrap_unit_f64(initial_phase),
            smooth_ratio: 1.0,
            smooth_mix: 1.0,
            smooth_feedback: 0.0,
            smooth_gain: 1.0,
            smooth_coeff: smoothing_coeff_from_ms(15.0, sr),
            damp_state: 0.0,
            damp_coeff: lowpass_coeff_from_hz(12_000.0, sr),
            dc_x1: 0.0,
            dc_y1: 0.0,
            dc_coeff: dc_blocker_coeff(sr),
            last_wet: 0.0,
            peak_in: 0.0,
            peak_out: 0.0,
            energy_sum: 0.0,
            energy_count: 0,
            non_finite_count: 0,
            processed_frames: 0,
            last_window_sum: 1.0,
        }
    }

    pub fn reset(&mut self, initial_phase: f64) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
        self.phase = wrap_unit_f64(initial_phase);
        self.damp_state = 0.0;
        self.dc_x1 = 0.0;
        self.dc_y1 = 0.0;
        self.last_wet = 0.0;
        self.peak_in = 0.0;
        self.peak_out = 0.0;
        self.energy_sum = 0.0;
        self.energy_count = 0;
        self.non_finite_count = 0;
        self.processed_frames = 0;
        self.last_window_sum = 1.0;
    }

    pub fn sync_parameters(&mut self, config: &PitchShifterConfig) {
        self.smooth_ratio = config.pitch_ratio();
        self.smooth_mix = config.mix;
        self.smooth_feedback = config.feedback;
        self.smooth_gain = db_to_linear(config.output_gain_db);
        self.smooth_coeff = smoothing_coeff_from_ms(config.smoothing_ms, config.sample_rate);
        self.damp_coeff = lowpass_coeff_from_hz(config.high_cut_hz, config.sample_rate);
        self.dc_coeff = dc_blocker_coeff(config.sample_rate);
    }

    pub fn process_sample(&mut self, input: f32, config: &PitchShifterConfig) -> f32 {
        let (clean_in, bad_in) = sanitize_f32(input);
        if bad_in {
            self.non_finite_count += 1;
        }
        let abs_in = abs_f32(clean_in);
        if abs_in > self.peak_in {
            self.peak_in = abs_in;
        }

        let target_ratio = config.pitch_ratio();
        let target_mix = config.mix;
        let target_fb = config.feedback;
        let target_gain = db_to_linear(config.output_gain_db);
        self.smooth_coeff = smoothing_coeff_from_ms(config.smoothing_ms, config.sample_rate);
        self.damp_coeff = lowpass_coeff_from_hz(config.high_cut_hz, config.sample_rate);

        let alpha = self.smooth_coeff;
        self.smooth_ratio += alpha * (target_ratio - self.smooth_ratio);
        self.smooth_mix += alpha * (target_mix - self.smooth_mix);
        self.smooth_feedback += alpha * (target_fb - self.smooth_feedback);
        self.smooth_gain += alpha * (target_gain - self.smooth_gain);

        let fb_raw = self.last_wet * self.smooth_feedback;
        self.damp_state += self.damp_coeff * (fb_raw - self.damp_state);
        self.damp_state = sanitize_f64_quiet(self.damp_state);
        let dc_out = self.damp_state - self.dc_x1 + self.dc_coeff * self.dc_y1;
        self.dc_x1 = self.damp_state;
        self.dc_y1 = sanitize_f64_quiet(dc_out);
        let fb_signal = if config.soft_clip_feedback {
            soft_limit_f64(self.dc_y1)
        } else {
            clamp_f64(self.dc_y1, -1.5, 1.5)
        };

        let write_val = sanitize_f32_quiet((clean_in as f64 + fb_signal) as f32);
        self.buffer[self.write_pos] = write_val;

        let win_f = config.window_samples as f64;
        let phase_0 = self.phase;
        let phase_1 = wrap_unit_f64(phase_0 + 0.5);

        let delay_0 = MIN_DELAY_SAMPLES + phase_0 * win_f;
        let delay_1 = MIN_DELAY_SAMPLES + phase_1 * win_f;

        let s0 = read_interpolated(&self.buffer, self.write_pos, delay_0, config.interpolation);
        let s1 = read_interpolated(&self.buffer, self.write_pos, delay_1, config.interpolation);

        let w0 = eval_window(phase_0, config.window_blend);
        let w1 = eval_window(phase_1, config.window_blend);
        self.last_window_sum = w0 + w1;

        let wet = sanitize_f64_quiet(s0 * w0 + s1 * w1);
        self.last_wet = wet;

        let delta_phase = (1.0 - self.smooth_ratio) / win_f;
        self.phase = wrap_unit_f64(self.phase + delta_phase);
        self.write_pos = (self.write_pos + 1) & BUFFER_MASK;

        let out_raw = if config.bypass {
            clean_in
        } else {
            let dry = clean_in as f64;
            let blended = dry * (1.0 - self.smooth_mix) + wet * self.smooth_mix;
            (blended * self.smooth_gain) as f32
        };

        let (clean_out, bad_out) = sanitize_f32(out_raw);
        if bad_out {
            self.non_finite_count += 1;
        }
        let abs_out = abs_f32(clean_out);
        if abs_out > self.peak_out {
            self.peak_out = abs_out;
        }
        let out_f64 = clean_out as f64;
        self.energy_sum += out_f64 * out_f64;
        self.energy_count += 1;
        self.processed_frames += 1;

        clean_out
    }

    pub fn telemetry(&self) -> PitchShifterTelemetry {
        let rms = if self.energy_count > 0 {
            sqrt_f64(self.energy_sum / (self.energy_count as f64)) as f32
        } else {
            0.0
        };
        PitchShifterTelemetry {
            peak_in: self.peak_in,
            peak_out: self.peak_out,
            rms_out: rms,
            current_ratio: self.smooth_ratio,
            tap0_phase: self.phase,
            tap1_phase: wrap_unit_f64(self.phase + 0.5),
            window_gain_sum: self.last_window_sum,
            non_finite_sanitized_count: self.non_finite_count,
            processed_frames: self.processed_frames,
        }
    }

    pub fn reset_meters(&mut self) {
        self.peak_in = 0.0;
        self.peak_out = 0.0;
        self.energy_sum = 0.0;
        self.energy_count = 0;
    }
}

pub struct DualTapPitchShifter {
    config: PitchShifterConfig,
    left: DualTapPitchShifterChannel,
    right: DualTapPitchShifterChannel,
}

impl DualTapPitchShifter {
    pub fn new(config: PitchShifterConfig) -> Result<Self, PitchShifterError> {
        config.validate()?;
        let mut left = DualTapPitchShifterChannel::new(config.sample_rate, 0.0);
        let mut right =
            DualTapPitchShifterChannel::new(config.sample_rate, config.stereo_phase_offset);
        left.sync_parameters(&config);
        right.sync_parameters(&config);
        Ok(Self {
            config,
            left,
            right,
        })
    }

    pub fn config(&self) -> &PitchShifterConfig {
        &self.config
    }

    pub fn reconfigure(&mut self, config: PitchShifterConfig) -> Result<(), PitchShifterError> {
        config.validate()?;
        let sr_changed = abs_f64(config.sample_rate - self.config.sample_rate) > 1.0e-9;
        self.config = config;
        if sr_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn set_semitones(&mut self, semitones: f64) -> Result<(), PitchShifterError> {
        let mut next = self.config;
        next.semitones = semitones;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn set_cents(&mut self, cents: f64) -> Result<(), PitchShifterError> {
        let mut next = self.config;
        next.cents = cents;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), PitchShifterError> {
        let mut next = self.config;
        next.mix = mix;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn set_feedback(&mut self, feedback: f64) -> Result<(), PitchShifterError> {
        let mut next = self.config;
        next.feedback = feedback;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn reset(&mut self) {
        self.left.reset(0.0);
        self.right.reset(self.config.stereo_phase_offset);
        self.left.sync_parameters(&self.config);
        self.right.sync_parameters(&self.config);
    }

    pub fn latency_samples(&self) -> usize {
        self.config.latency_samples()
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        self.left.process_sample(input, &self.config)
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let out_l = self.left.process_sample(left, &self.config);
        let out_r = self.right.process_sample(right, &self.config);
        (out_l, out_r)
    }

    pub fn process_mono_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), PitchShifterError> {
        if input.len() != output.len() {
            return Err(PitchShifterError::BufferLengthMismatch);
        }
        let mut i = 0usize;
        while i < input.len() {
            output[i] = self.left.process_sample(input[i], &self.config);
            i += 1;
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), PitchShifterError> {
        if in_l.len() != in_r.len() || in_l.len() != out_l.len() || in_l.len() != out_r.len() {
            return Err(PitchShifterError::BufferLengthMismatch);
        }
        let mut i = 0usize;
        while i < in_l.len() {
            out_l[i] = self.left.process_sample(in_l[i], &self.config);
            out_r[i] = self.right.process_sample(in_r[i], &self.config);
            i += 1;
        }
        Ok(())
    }

    pub fn process_interleaved(
        &mut self,
        channels: usize,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), PitchShifterError> {
        if channels == 0 || channels > 2 {
            return Err(PitchShifterError::InvalidChannelCount);
        }
        if input.len() != output.len() || input.len() % channels != 0 {
            return Err(PitchShifterError::BufferLengthMismatch);
        }
        if channels == 1 {
            return self.process_mono_block(input, output);
        }
        let mut i = 0usize;
        while i < input.len() {
            let (l, r) = self.process_stereo_frame(input[i], input[i + 1]);
            output[i] = l;
            output[i + 1] = r;
            i += 2;
        }
        Ok(())
    }

    pub fn telemetry_left(&self) -> PitchShifterTelemetry {
        self.left.telemetry()
    }

    pub fn telemetry_right(&self) -> PitchShifterTelemetry {
        self.right.telemetry()
    }

    pub fn audit(&self) -> Result<PitchShifterAudit, PitchShifterError> {
        audit_config(&self.config)
    }
}

pub fn eval_window(phase: f64, mode: WindowBlendMode) -> f64 {
    let p = wrap_unit_f64(phase);
    let hann = 0.5 * (1.0 - cos_f64(TAU * p));
    match mode {
        WindowBlendMode::HannAmplitudeCola => hann,
        WindowBlendMode::HannSqrtPower => sqrt_f64(clamp_f64(hann, 0.0, 1.0)),
        WindowBlendMode::HannTukeyHybrid => {
            if p < 0.25 {
                0.5 * (1.0 - cos_f64(PI * p * 4.0))
            } else if p <= 0.75 {
                1.0
            } else {
                0.5 * (1.0 - cos_f64(PI * (1.0 - p) * 4.0))
            }
        }
    }
}

fn read_interpolated(
    buffer: &[f32; BUFFER_LEN],
    write_pos: usize,
    delay: f64,
    mode: InterpolationMode,
) -> f64 {
    let d = clamp_f64(delay, MIN_DELAY_SAMPLES, (BUFFER_LEN - 4) as f64);
    let int_part = floor_f64(d) as usize;
    let frac = d - (int_part as f64);
    let idx0 = (write_pos + BUFFER_LEN - int_part) & BUFFER_MASK;
    match mode {
        InterpolationMode::Linear => {
            let idx1 = (idx0 + BUFFER_LEN - 1) & BUFFER_MASK;
            let y0 = buffer[idx0] as f64;
            let y1 = buffer[idx1] as f64;
            y0 + frac * (y1 - y0)
        }
        InterpolationMode::CubicHermite => {
            let ym1 = buffer[(idx0 + 1) & BUFFER_MASK] as f64;
            let y0 = buffer[idx0] as f64;
            let y1 = buffer[(idx0 + BUFFER_LEN - 1) & BUFFER_MASK] as f64;
            let y2 = buffer[(idx0 + BUFFER_LEN - 2) & BUFFER_MASK] as f64;
            let c0 = y0;
            let c1 = 0.5 * (y1 - ym1);
            let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
            let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
            ((c3 * frac + c2) * frac + c1) * frac + c0
        }
        InterpolationMode::Lagrange4 => {
            let ym1 = buffer[(idx0 + 1) & BUFFER_MASK] as f64;
            let y0 = buffer[idx0] as f64;
            let y1 = buffer[(idx0 + BUFFER_LEN - 1) & BUFFER_MASK] as f64;
            let y2 = buffer[(idx0 + BUFFER_LEN - 2) & BUFFER_MASK] as f64;
            let fm1 = frac + 1.0;
            let f0 = frac;
            let f1 = frac - 1.0;
            let f2 = frac - 2.0;
            let l_m1 = -f0 * f1 * f2 / 6.0;
            let l_0 = fm1 * f1 * f2 * 0.5;
            let l_1 = -fm1 * f0 * f2 * 0.5;
            let l_2 = fm1 * f0 * f1 / 6.0;
            ym1 * l_m1 + y0 * l_0 + y1 * l_1 + y2 * l_2
        }
    }
}

fn smoothing_coeff_from_ms(ms: f64, sample_rate: f64) -> f64 {
    if ms <= 0.0 {
        1.0
    } else {
        let tau_samples = (ms * 0.001) * sample_rate;
        clamp_f64(1.0 - exp_f64(-1.0 / tau_samples), 1.0e-6, 1.0)
    }
}

fn lowpass_coeff_from_hz(hz: f64, sample_rate: f64) -> f64 {
    let omega = TAU * clamp_f64(hz, 20.0, sample_rate * 0.49) / sample_rate;
    clamp_f64(1.0 - exp_f64(-omega), 1.0e-6, 1.0)
}

fn dc_blocker_coeff(sample_rate: f64) -> f64 {
    clamp_f64(exp_f64(-TAU * 18.0 / sample_rate), 0.9, 0.9999)
}

fn soft_limit_f64(x: f64) -> f64 {
    let ax = abs_f64(x);
    if ax <= 0.8 {
        x
    } else {
        let excess = ax - 0.8;
        let compressed = 0.8 + excess / (1.0 + excess * 2.5);
        if x < 0.0 { -compressed } else { compressed }
    }
}

fn sanitize_f32(x: f32) -> (f32, bool) {
    if !x.is_finite() {
        (0.0, true)
    } else if abs_f32(x) < SUBNORMAL_THRESHOLD_F32 {
        (0.0, false)
    } else {
        (x, false)
    }
}

fn sanitize_f32_quiet(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < SUBNORMAL_THRESHOLD_F32 {
        0.0
    } else {
        x
    }
}

fn sanitize_f64_quiet(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < SUBNORMAL_THRESHOLD_F64 {
        0.0
    } else {
        x
    }
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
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

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

fn wrap_unit_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let y = x - floor_f64(x);
    if y >= 1.0 || y < 0.0 { 0.0 } else { y }
}

pub fn sin_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let turns = x / TAU;
    let mut r = (turns - floor_f64(turns + 0.5)) * TAU;
    if r > PI * 0.5 {
        r = PI - r;
    } else if r < -PI * 0.5 {
        r = -PI - r;
    }
    let x2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut n = 1u32;
    while n <= 12 {
        term *= -x2 / ((2 * n) as f64 * (2 * n + 1) as f64);
        sum += term;
        n += 1;
    }
    sum
}

pub fn cos_f64(x: f64) -> f64 {
    sin_f64(x + PI * 0.5)
}

pub fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut g = f64::from_bits(approx_bits);
    let mut i = 0u32;
    while i < 6 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() {
            f64::INFINITY
        } else {
            0.0
        };
    }
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k = floor_f64(clamped / LN_2 + 0.5) as i32;
    let r = clamped - (k as f64) * LN_2;
    let mut term = 1.0f64;
    let mut sum = 1.0f64;
    let mut n = 1u32;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    ldexp_f64(sum, k)
}

pub fn pow2_f64(x: f64) -> f64 {
    exp_f64(x * LN_2)
}

pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 52) & 0x7ff) as i32) - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let m = f64::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut n = 1u32;
    while n <= 15 {
        term *= t2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    2.0 * sum + (exp as f64) * LN_2
}

pub fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * LOG10_E
}

pub fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN_2 / 6.020_599_913_279_624))
}

pub fn linear_to_db(lin: f64) -> f64 {
    if lin <= 1.0e-12 {
        -240.0
    } else {
        20.0 * log10_f64(lin)
    }
}

fn ldexp_f64(mut val: f64, mut exp: i32) -> f64 {
    if val == 0.0 || !val.is_finite() {
        return val;
    }
    while exp > 1000 {
        val *= f64::from_bits(0x7e70_0000_0000_0000);
        exp -= 1000;
    }
    while exp < -1000 {
        val *= f64::from_bits(0x0170_0000_0000_0000);
        exp += 1000;
    }
    let biased = (exp + 1023) as u64;
    val * f64::from_bits(biased << 52)
}

fn fnv_u8(h: u64, b: u8) -> u64 {
    (h ^ (b as u64)).wrapping_mul(FNV_PRIME)
}

fn fnv_u64(mut h: u64, v: u64) -> u64 {
    let bytes = v.to_le_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        h = fnv_u8(h, bytes[i]);
        i += 1;
    }
    h
}

#[cfg(test)]
mod tests;
