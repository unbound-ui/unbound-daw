#![cfg_attr(not(test), no_std)]

use core::fmt;

const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const RING_BUFFER_LEN: usize = MAX_LOOKAHEAD_SAMPLES + 1;
const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 24.0;
const MIN_CEILING_DB: f64 = -24.0;
const MAX_CEILING_DB: f64 = 0.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 500.0;
const MIN_STEREO_LINK: f64 = 0.0;
const MAX_STEREO_LINK: f64 = 1.0;
const MIN_MIX: f64 = 0.0;
const MAX_MIX: f64 = 1.0;
const MIN_OUTPUT_TRIM_DB: f64 = -24.0;
const MAX_OUTPUT_TRIM_DB: f64 = 12.0;
const MIN_LINEAR_FLOOR: f64 = 1.0e-12;
const SILENCE_DB: f64 = -240.0;
const LN_2: f64 = 0.693_147_180_559_945_3;
const LN_10: f64 = 2.302_585_092_994_046;
const LN_10_OVER_20: f64 = 0.115_129_254_649_702_29;
const TWENTY_OVER_LN_10: f64 = 8.685_889_638_065_037;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;
const SQRT_HALF: f64 = 0.707_106_781_186_547_6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipperError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidCeilingDb,
    InvalidLookaheadSamples,
    InvalidReleaseMs,
    InvalidStereoLink,
    InvalidMix,
    InvalidOutputTrimDb,
    BufferLengthMismatch,
    NonFiniteInput,
}

impl ClipperError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限数值",
            Self::InvalidDriveDb => "驱动增益无效，必须在 -24.0 dB 至 24.0 dB 之间且为有限数值",
            Self::InvalidCeilingDb => "砖墙上限无效，必须在 -24.0 dB 至 0.0 dB 之间且为有限数值",
            Self::InvalidLookaheadSamples => "前瞻采样数无效，必须在 0 至 512 采样之间",
            Self::InvalidReleaseMs => "释放时间无效，必须在 1.0 ms 至 500.0 ms 之间且为有限数值",
            Self::InvalidStereoLink => "立体声联动系数无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidMix => "干湿混合比无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidOutputTrimDb => {
                "输出微调增益无效，必须在 -24.0 dB 至 12.0 dB 之间且为有限数值"
            }
            Self::BufferLengthMismatch => "输入或输出缓冲区长度不一致",
            Self::NonFiniteInput => "输入音频包含非有限数值",
        }
    }
}

impl fmt::Display for ClipperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ClipperMode {
    HardClip,
    #[default]
    LookaheadBrickwall,
    HybridLookaheadClip,
}

impl ClipperMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::HardClip => "硬拐点直接削波",
            Self::LookaheadBrickwall => "前瞻砖墙峰值限制削波",
            Self::HybridLookaheadClip => "前瞻混合硬拐点削波",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrickwallClipperConfig {
    pub sample_rate_hz: f64,
    pub drive_db: f64,
    pub ceiling_db: f64,
    pub lookahead_samples: usize,
    pub release_ms: f64,
    pub stereo_link: f64,
    pub mix: f64,
    pub output_trim_db: f64,
    pub mode: ClipperMode,
    pub reject_non_finite: bool,
    pub bypass: bool,
}

impl Default for BrickwallClipperConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            drive_db: 0.0,
            ceiling_db: -0.1,
            lookahead_samples: 64,
            release_ms: 25.0,
            stereo_link: 1.0,
            mix: 1.0,
            output_trim_db: 0.0,
            mode: ClipperMode::LookaheadBrickwall,
            reject_non_finite: false,
            bypass: false,
        }
    }
}

impl BrickwallClipperConfig {
    pub fn validate(&self) -> Result<(), ClipperError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ClipperError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(ClipperError::InvalidDriveDb);
        }
        if !self.ceiling_db.is_finite()
            || self.ceiling_db < MIN_CEILING_DB
            || self.ceiling_db > MAX_CEILING_DB
        {
            return Err(ClipperError::InvalidCeilingDb);
        }
        if self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(ClipperError::InvalidLookaheadSamples);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(ClipperError::InvalidReleaseMs);
        }
        if !self.stereo_link.is_finite()
            || self.stereo_link < MIN_STEREO_LINK
            || self.stereo_link > MAX_STEREO_LINK
        {
            return Err(ClipperError::InvalidStereoLink);
        }
        if !self.mix.is_finite() || self.mix < MIN_MIX || self.mix > MAX_MIX {
            return Err(ClipperError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(ClipperError::InvalidOutputTrimDb);
        }
        Ok(())
    }

    pub fn with_lookahead_ms(mut self, lookahead_ms: f64) -> Self {
        if lookahead_ms.is_finite() && self.sample_rate_hz.is_finite() && self.sample_rate_hz > 0.0
        {
            let clamped_ms = max_f64(0.0, lookahead_ms);
            let raw = clamped_ms * 0.001 * self.sample_rate_hz + 0.5;
            let samples = raw as usize;
            self.lookahead_samples = if samples > MAX_LOOKAHEAD_SAMPLES {
                MAX_LOOKAHEAD_SAMPLES
            } else {
                samples
            };
        }
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrickwallClipperTelemetry {
    pub input_peak_linear: f64,
    pub output_peak_linear: f64,
    pub gain_reduction_db: f64,
    pub max_gain_reduction_db: f64,
    pub clipped_samples: u64,
    pub total_frames: u64,
    pub latency_samples: usize,
    pub current_gain_linear: f64,
    pub ceiling_linear: f64,
    pub is_limiting: bool,
    pub is_clipping: bool,
}

impl Default for BrickwallClipperTelemetry {
    fn default() -> Self {
        Self {
            input_peak_linear: 0.0,
            output_peak_linear: 0.0,
            gain_reduction_db: 0.0,
            max_gain_reduction_db: 0.0,
            clipped_samples: 0,
            total_frames: 0,
            latency_samples: 0,
            current_gain_linear: 1.0,
            ceiling_linear: db_to_linear(-0.1),
            is_limiting: false,
            is_clipping: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct HardKneePeakBrickwallLookaheadClipperDsp {
    config: BrickwallClipperConfig,
    delay_l: [f64; RING_BUFFER_LEN],
    delay_r: [f64; RING_BUFFER_LEN],
    dry_l: [f64; RING_BUFFER_LEN],
    dry_r: [f64; RING_BUFFER_LEN],
    write_index: usize,
    env_gain_l: f64,
    env_gain_r: f64,
    drive_linear: f64,
    ceiling_linear: f64,
    output_trim_linear: f64,
    release_coeff: f64,
    telemetry: BrickwallClipperTelemetry,
}

impl Default for HardKneePeakBrickwallLookaheadClipperDsp {
    fn default() -> Self {
        Self::default_48k()
    }
}

impl HardKneePeakBrickwallLookaheadClipperDsp {
    pub fn new(config: BrickwallClipperConfig) -> Result<Self, ClipperError> {
        config.validate()?;
        let drive_linear = db_to_linear(config.drive_db);
        let ceiling_linear = max_f64(db_to_linear(config.ceiling_db), MIN_LINEAR_FLOOR);
        let output_trim_linear = db_to_linear(config.output_trim_db);
        let release_coeff = compute_release_coeff(config.release_ms, config.sample_rate_hz);
        let telemetry = BrickwallClipperTelemetry {
            latency_samples: config.lookahead_samples,
            ceiling_linear,
            ..BrickwallClipperTelemetry::default()
        };
        Ok(Self {
            config,
            delay_l: [0.0; RING_BUFFER_LEN],
            delay_r: [0.0; RING_BUFFER_LEN],
            dry_l: [0.0; RING_BUFFER_LEN],
            dry_r: [0.0; RING_BUFFER_LEN],
            write_index: 0,
            env_gain_l: 1.0,
            env_gain_r: 1.0,
            drive_linear,
            ceiling_linear,
            output_trim_linear,
            release_coeff,
            telemetry,
        })
    }

    pub fn default_48k() -> Self {
        let config = BrickwallClipperConfig::default();
        let drive_linear = db_to_linear(config.drive_db);
        let ceiling_linear = max_f64(db_to_linear(config.ceiling_db), MIN_LINEAR_FLOOR);
        let output_trim_linear = db_to_linear(config.output_trim_db);
        let release_coeff = compute_release_coeff(config.release_ms, config.sample_rate_hz);
        Self {
            config,
            delay_l: [0.0; RING_BUFFER_LEN],
            delay_r: [0.0; RING_BUFFER_LEN],
            dry_l: [0.0; RING_BUFFER_LEN],
            dry_r: [0.0; RING_BUFFER_LEN],
            write_index: 0,
            env_gain_l: 1.0,
            env_gain_r: 1.0,
            drive_linear,
            ceiling_linear,
            output_trim_linear,
            release_coeff,
            telemetry: BrickwallClipperTelemetry {
                latency_samples: config.lookahead_samples,
                ceiling_linear,
                ..BrickwallClipperTelemetry::default()
            },
        }
    }

    pub fn max_lookahead_samples() -> usize {
        MAX_LOOKAHEAD_SAMPLES
    }

    pub fn config(&self) -> BrickwallClipperConfig {
        self.config
    }

    pub fn set_config(&mut self, config: BrickwallClipperConfig) -> Result<(), ClipperError> {
        config.validate()?;
        self.config = config;
        self.drive_linear = db_to_linear(config.drive_db);
        self.ceiling_linear = max_f64(db_to_linear(config.ceiling_db), MIN_LINEAR_FLOOR);
        self.output_trim_linear = db_to_linear(config.output_trim_db);
        self.release_coeff = compute_release_coeff(config.release_ms, config.sample_rate_hz);
        self.telemetry.latency_samples = config.lookahead_samples;
        self.telemetry.ceiling_linear = self.ceiling_linear;
        Ok(())
    }

    pub fn latency_samples(&self) -> usize {
        self.config.lookahead_samples
    }

    pub fn reset(&mut self) {
        self.delay_l = [0.0; RING_BUFFER_LEN];
        self.delay_r = [0.0; RING_BUFFER_LEN];
        self.dry_l = [0.0; RING_BUFFER_LEN];
        self.dry_r = [0.0; RING_BUFFER_LEN];
        self.write_index = 0;
        self.env_gain_l = 1.0;
        self.env_gain_r = 1.0;
        self.reset_telemetry();
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = BrickwallClipperTelemetry {
            latency_samples: self.config.lookahead_samples,
            ceiling_linear: self.ceiling_linear,
            ..BrickwallClipperTelemetry::default()
        };
    }

    pub fn telemetry(&self) -> BrickwallClipperTelemetry {
        self.telemetry
    }

    pub fn hard_clip_sample(sample: f64, ceiling: f64) -> f64 {
        let safe_ceiling = max_f64(abs_f64(sanitize_sample(ceiling)), 0.0);
        let safe_sample = sanitize_sample(sample);
        clamp_f64(safe_sample, -safe_ceiling, safe_ceiling)
    }

    pub fn db_to_linear(db: f64) -> f64 {
        db_to_linear(db)
    }

    pub fn linear_to_db(linear: f64) -> f64 {
        linear_to_db(linear)
    }

    pub fn process_mono_sample(&mut self, input: f64) -> f64 {
        let (out_l, _) = self.process_stereo_sample(input, input);
        out_l
    }

    pub fn process_stereo_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let in_peak = max_f64(abs_f64(in_l), abs_f64(in_r));

        let driven_l = in_l * self.drive_linear;
        let driven_r = in_r * self.drive_linear;

        self.delay_l[self.write_index] = driven_l;
        self.delay_r[self.write_index] = driven_r;
        self.dry_l[self.write_index] = in_l;
        self.dry_r[self.write_index] = in_r;

        let lookahead = self.config.lookahead_samples;
        let read_index = (self.write_index + RING_BUFFER_LEN - lookahead) % RING_BUFFER_LEN;

        let delayed_l = self.delay_l[read_index];
        let delayed_r = self.delay_r[read_index];
        let dry_delayed_l = self.dry_l[read_index];
        let dry_delayed_r = self.dry_r[read_index];

        let mut peak_l = 0.0;
        let mut peak_r = 0.0;
        let mut offset = 0usize;
        while offset <= lookahead {
            let idx = (read_index + offset) % RING_BUFFER_LEN;
            let al = abs_f64(self.delay_l[idx]);
            let ar = abs_f64(self.delay_r[idx]);
            if al > peak_l {
                peak_l = al;
            }
            if ar > peak_r {
                peak_r = ar;
            }
            offset += 1;
        }

        self.write_index = (self.write_index + 1) % RING_BUFFER_LEN;

        if self.config.bypass {
            let out_peak = max_f64(abs_f64(dry_delayed_l), abs_f64(dry_delayed_r));
            if in_peak > self.telemetry.input_peak_linear {
                self.telemetry.input_peak_linear = in_peak;
            }
            if out_peak > self.telemetry.output_peak_linear {
                self.telemetry.output_peak_linear = out_peak;
            }
            self.telemetry.gain_reduction_db = 0.0;
            self.telemetry.current_gain_linear = 1.0;
            self.telemetry.is_limiting = false;
            self.telemetry.is_clipping = false;
            self.telemetry.total_frames = self.telemetry.total_frames.saturating_add(1);
            return (dry_delayed_l, dry_delayed_r);
        }

        let peak_linked = max_f64(peak_l, peak_r);
        let link = self.config.stereo_link;
        let det_l = peak_l + link * (peak_linked - peak_l);
        let det_r = peak_r + link * (peak_linked - peak_r);

        let target_l = if det_l > self.ceiling_linear {
            self.ceiling_linear / det_l
        } else {
            1.0
        };
        let target_r = if det_r > self.ceiling_linear {
            self.ceiling_linear / det_r
        } else {
            1.0
        };

        let (wet_l, wet_r, eff_gain_l, eff_gain_r, clipped_this_frame) = match self.config.mode {
            ClipperMode::HardClip => {
                self.env_gain_l = 1.0;
                self.env_gain_r = 1.0;
                let clip_l = abs_f64(delayed_l) > self.ceiling_linear;
                let clip_r = abs_f64(delayed_r) > self.ceiling_linear;
                let wl = clamp_f64(delayed_l, -self.ceiling_linear, self.ceiling_linear);
                let wr = clamp_f64(delayed_r, -self.ceiling_linear, self.ceiling_linear);
                let gl = if clip_l && abs_f64(delayed_l) > MIN_LINEAR_FLOOR {
                    self.ceiling_linear / abs_f64(delayed_l)
                } else {
                    1.0
                };
                let gr = if clip_r && abs_f64(delayed_r) > MIN_LINEAR_FLOOR {
                    self.ceiling_linear / abs_f64(delayed_r)
                } else {
                    1.0
                };
                (wl, wr, gl, gr, clip_l || clip_r)
            }
            ClipperMode::LookaheadBrickwall => {
                self.env_gain_l = update_envelope(self.env_gain_l, target_l, self.release_coeff);
                self.env_gain_r = update_envelope(self.env_gain_r, target_r, self.release_coeff);
                let pre_l = delayed_l * self.env_gain_l;
                let pre_r = delayed_r * self.env_gain_r;
                let clip_l = abs_f64(pre_l) > self.ceiling_linear;
                let clip_r = abs_f64(pre_r) > self.ceiling_linear;
                let wl = clamp_f64(pre_l, -self.ceiling_linear, self.ceiling_linear);
                let wr = clamp_f64(pre_r, -self.ceiling_linear, self.ceiling_linear);
                (wl, wr, self.env_gain_l, self.env_gain_r, clip_l || clip_r)
            }
            ClipperMode::HybridLookaheadClip => {
                self.env_gain_l = update_envelope(self.env_gain_l, target_l, self.release_coeff);
                self.env_gain_r = update_envelope(self.env_gain_r, target_r, self.release_coeff);
                let blend_l = 1.0 - 0.5 * (1.0 - self.env_gain_l);
                let blend_r = 1.0 - 0.5 * (1.0 - self.env_gain_r);
                let pre_l = delayed_l * blend_l;
                let pre_r = delayed_r * blend_r;
                let clip_l = abs_f64(pre_l) > self.ceiling_linear;
                let clip_r = abs_f64(pre_r) > self.ceiling_linear;
                let wl = clamp_f64(pre_l, -self.ceiling_linear, self.ceiling_linear);
                let wr = clamp_f64(pre_r, -self.ceiling_linear, self.ceiling_linear);
                (wl, wr, blend_l, blend_r, clip_l || clip_r)
            }
        };

        let mix = self.config.mix;
        let out_l = (dry_delayed_l * (1.0 - mix) + wet_l * mix) * self.output_trim_linear;
        let out_r = (dry_delayed_r * (1.0 - mix) + wet_r * mix) * self.output_trim_linear;

        let out_peak = max_f64(abs_f64(out_l), abs_f64(out_r));
        let min_gain = clamp_f64(min_f64(eff_gain_l, eff_gain_r), MIN_LINEAR_FLOOR, 1.0);
        let gr_db = if min_gain < 1.0 - MIN_LINEAR_FLOOR {
            linear_to_db(min_gain)
        } else {
            0.0
        };

        if in_peak > self.telemetry.input_peak_linear {
            self.telemetry.input_peak_linear = in_peak;
        }
        if out_peak > self.telemetry.output_peak_linear {
            self.telemetry.output_peak_linear = out_peak;
        }
        self.telemetry.gain_reduction_db = gr_db;
        if gr_db < self.telemetry.max_gain_reduction_db {
            self.telemetry.max_gain_reduction_db = gr_db;
        }
        self.telemetry.current_gain_linear = min_gain;
        self.telemetry.is_limiting = gr_db < -1.0e-4;
        self.telemetry.is_clipping = clipped_this_frame;
        if clipped_this_frame {
            self.telemetry.clipped_samples = self.telemetry.clipped_samples.saturating_add(1);
        }
        self.telemetry.total_frames = self.telemetry.total_frames.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f64]) -> Result<(), ClipperError> {
        if self.config.reject_non_finite {
            for &sample in buffer.iter() {
                if !sample.is_finite() {
                    return Err(ClipperError::NonFiniteInput);
                }
            }
        }
        for sample in buffer.iter_mut() {
            *sample = self.process_mono_sample(*sample);
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), ClipperError> {
        if left.len() != right.len() {
            return Err(ClipperError::BufferLengthMismatch);
        }
        if self.config.reject_non_finite {
            for (&l, &r) in left.iter().zip(right.iter()) {
                if !l.is_finite() || !r.is_finite() {
                    return Err(ClipperError::NonFiniteInput);
                }
            }
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_stereo_sample(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }

    pub fn process_mono_copy(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), ClipperError> {
        if input.len() != output.len() {
            return Err(ClipperError::BufferLengthMismatch);
        }
        if self.config.reject_non_finite {
            for &sample in input.iter() {
                if !sample.is_finite() {
                    return Err(ClipperError::NonFiniteInput);
                }
            }
        }
        for (&inp, out) in input.iter().zip(output.iter_mut()) {
            *out = self.process_mono_sample(inp);
        }
        Ok(())
    }

    pub fn process_stereo_copy(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), ClipperError> {
        if in_l.len() != in_r.len() || in_l.len() != out_l.len() || in_l.len() != out_r.len() {
            return Err(ClipperError::BufferLengthMismatch);
        }
        if self.config.reject_non_finite {
            for (&l, &r) in in_l.iter().zip(in_r.iter()) {
                if !l.is_finite() || !r.is_finite() {
                    return Err(ClipperError::NonFiniteInput);
                }
            }
        }
        for i in 0..in_l.len() {
            let (ol, or) = self.process_stereo_sample(in_l[i], in_r[i]);
            out_l[i] = ol;
            out_r[i] = or;
        }
        Ok(())
    }

    pub fn flush_tail_stereo(
        &mut self,
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<usize, ClipperError> {
        if out_l.len() != out_r.len() {
            return Err(ClipperError::BufferLengthMismatch);
        }
        let count = if out_l.len() < self.config.lookahead_samples {
            out_l.len()
        } else {
            self.config.lookahead_samples
        };
        for i in 0..count {
            let (ol, or) = self.process_stereo_sample(0.0, 0.0);
            out_l[i] = ol;
            out_r[i] = or;
        }
        Ok(count)
    }
}

fn update_envelope(current: f64, target: f64, release_coeff: f64) -> f64 {
    if target < current {
        target
    } else {
        let next = release_coeff * current + (1.0 - release_coeff) * target;
        clamp_f64(next, MIN_LINEAR_FLOOR, 1.0)
    }
}

fn compute_release_coeff(release_ms: f64, sample_rate_hz: f64) -> f64 {
    let time_samples = max_f64(release_ms * 0.001 * sample_rate_hz, 1.0);
    clamp_f64(exp_core(-1.0 / time_samples), 0.0, 0.999_999)
}

fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a <= b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    min_f64(max_f64(x, lo), hi)
}

fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= SILENCE_DB {
        return 0.0;
    }
    let clamped = clamp_f64(db, SILENCE_DB, 120.0);
    exp_core(clamped * LN_10_OVER_20)
}

fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_LINEAR_FLOOR {
        return SILENCE_DB;
    }
    TWENTY_OVER_LN_10 * ln_core(linear)
}

fn exp_core(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::from_bits(0x7FE0_0000_0000_0000);
    }
    let k_float = x * INV_LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i64
    } else {
        (k_float - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1i32;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_core(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -700.0 * LN_10;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7FF) as i64 - 1023;
    let mant_bits = (bits & 0x000F_FFFF_FFFF_FFFF) | (1023u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    let mut k = exp_raw;
    if m < SQRT_HALF {
        m *= 2.0;
        k -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut acc = t;
    let mut denom = 3.0;
    while denom <= 19.0 {
        power *= t2;
        acc += power / denom;
        denom += 2.0;
    }
    (k as f64) * LN_2 + 2.0 * acc
}

#[cfg(test)]
mod tests;
