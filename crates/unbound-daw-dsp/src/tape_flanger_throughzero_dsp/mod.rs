use core::fmt;

const MAX_DELAY_SAMPLES: usize = 2048;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192000.0;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48000.0;
const MIN_RATE_HZ: f32 = 0.01;
const MAX_RATE_HZ: f32 = 12.0;
const MAX_DEPTH_MS: f32 = 10.0;
const MAX_CENTER_DELAY_MS: f32 = 15.0;
const MIN_CENTER_DELAY_MS: f32 = 0.25;
const MAX_FEEDBACK: f32 = 0.95;
const MIN_DAMPING_HZ: f32 = 250.0;
const MAX_DAMPING_HZ: f32 = 20000.0;
const MAX_DRIVE: f32 = 12.0;
const MAX_OUTPUT_TRIM_DB: f32 = 12.0;
const MIN_OUTPUT_TRIM_DB: f32 = -24.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const ZERO_FLANGE_EPS_SAMPLES: f32 = 0.05;
const SMOOTH_TAU_MS: f32 = 8.0;
const DC_BLOCKER_R: f32 = 0.995;
const TAU_F32: f32 = core::f32::consts::TAU;
const LN2_F32: f32 = core::f32::consts::LN_2;
const LN10_OVER_20: f32 = 0.115_129_255;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeLfoWaveform {
    Sine,
    Triangle,
    TapeWowDrift,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlangerPolarity {
    Positive,
    Inverted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeFlangerPreset {
    ClassicThroughZero,
    JetSweep,
    StereoRibbon,
    SubtleDoubleTrack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeFlangerError {
    InvalidSampleRate,
    InvalidRateHz,
    InvalidDepthMs,
    InvalidCenterDelayMs,
    InvalidManualOffset,
    InvalidFeedback,
    InvalidCrossFeedback,
    InvalidDampingHz,
    InvalidStereoPhaseDeg,
    InvalidMix,
    InvalidTapeDrive,
    InvalidOutputTrimDb,
    MismatchedChannelLength,
    OddInterleavedLength,
    DelayOverflow,
}

impl TapeFlangerError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 192000 Hz 之间且为有限值",
            Self::InvalidRateHz => "调制速率无效，必须在 0.01 Hz 至 12.0 Hz 之间且为有限值",
            Self::InvalidDepthMs => "调制深度无效，必须在 0.0 ms 至 10.0 ms 之间且为有限值",
            Self::InvalidCenterDelayMs => {
                "基准磁带延迟无效，必须在 0.25 ms 至 15.0 ms 之间且为有限值"
            }
            Self::InvalidManualOffset => "手动零点偏移无效，必须在 -1.0 至 1.0 之间且为有限值",
            Self::InvalidFeedback => "反馈量无效，必须在 -0.95 至 0.95 之间且为有限值",
            Self::InvalidCrossFeedback => "交叉反馈量无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidDampingHz => {
                "反馈高频阻尼截止频率无效，必须在 250 Hz 至 20000 Hz 之间且为有限值"
            }
            Self::InvalidStereoPhaseDeg => "立体声相位差无效，必须在 0 度至 360 度之间且为有限值",
            Self::InvalidMix => "干湿比无效，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidTapeDrive => "磁带饱和驱动无效，必须在 0.0 至 12.0 之间且为有限值",
            Self::InvalidOutputTrimDb => {
                "输出增益微调无效，必须在 -24.0 dB 至 12.0 dB 之间且为有限值"
            }
            Self::MismatchedChannelLength => "左右声道缓冲区长度不一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
            Self::DelayOverflow => "基准延迟与调制深度之和超出定长磁带缓冲容量",
        }
    }
}

impl fmt::Display for TapeFlangerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for TapeFlangerError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeFlangerConfig {
    pub sample_rate_hz: f32,
    pub rate_hz: f32,
    pub depth_ms: f32,
    pub center_delay_ms: f32,
    pub manual_offset: f32,
    pub feedback: f32,
    pub cross_feedback: f32,
    pub feedback_damping_hz: f32,
    pub stereo_phase_deg: f32,
    pub mix: f32,
    pub tape_drive: f32,
    pub output_trim_db: f32,
    pub waveform: TapeLfoWaveform,
    pub polarity: FlangerPolarity,
    pub bypass: bool,
}

impl Default for TapeFlangerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            rate_hz: 0.35,
            depth_ms: 2.4,
            center_delay_ms: 4.5,
            manual_offset: 0.0,
            feedback: 0.35,
            cross_feedback: 0.15,
            feedback_damping_hz: 6500.0,
            stereo_phase_deg: 90.0,
            mix: 0.5,
            tape_drive: 1.5,
            output_trim_db: 0.0,
            waveform: TapeLfoWaveform::TapeWowDrift,
            polarity: FlangerPolarity::Inverted,
            bypass: false,
        }
    }
}

impl TapeFlangerConfig {
    pub fn validate(&self) -> Result<(), TapeFlangerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TapeFlangerError::InvalidSampleRate);
        }
        if !self.rate_hz.is_finite() || self.rate_hz < MIN_RATE_HZ || self.rate_hz > MAX_RATE_HZ {
            return Err(TapeFlangerError::InvalidRateHz);
        }
        if !self.depth_ms.is_finite() || self.depth_ms < 0.0 || self.depth_ms > MAX_DEPTH_MS {
            return Err(TapeFlangerError::InvalidDepthMs);
        }
        if !self.center_delay_ms.is_finite()
            || self.center_delay_ms < MIN_CENTER_DELAY_MS
            || self.center_delay_ms > MAX_CENTER_DELAY_MS
        {
            return Err(TapeFlangerError::InvalidCenterDelayMs);
        }
        if !self.manual_offset.is_finite() || self.manual_offset < -1.0 || self.manual_offset > 1.0
        {
            return Err(TapeFlangerError::InvalidManualOffset);
        }
        if !self.feedback.is_finite()
            || self.feedback < -MAX_FEEDBACK
            || self.feedback > MAX_FEEDBACK
        {
            return Err(TapeFlangerError::InvalidFeedback);
        }
        if !self.cross_feedback.is_finite()
            || self.cross_feedback < 0.0
            || self.cross_feedback > 1.0
        {
            return Err(TapeFlangerError::InvalidCrossFeedback);
        }
        if !self.feedback_damping_hz.is_finite()
            || self.feedback_damping_hz < MIN_DAMPING_HZ
            || self.feedback_damping_hz > MAX_DAMPING_HZ
        {
            return Err(TapeFlangerError::InvalidDampingHz);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > 360.0
        {
            return Err(TapeFlangerError::InvalidStereoPhaseDeg);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TapeFlangerError::InvalidMix);
        }
        if !self.tape_drive.is_finite() || self.tape_drive < 0.0 || self.tape_drive > MAX_DRIVE {
            return Err(TapeFlangerError::InvalidTapeDrive);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(TapeFlangerError::InvalidOutputTrimDb);
        }
        let max_total_ms = self.center_delay_ms + self.depth_ms;
        let max_total_samples = max_total_ms * 0.001 * self.sample_rate_hz;
        if max_total_samples + 4.0 >= (MAX_DELAY_SAMPLES as f32) {
            return Err(TapeFlangerError::DelayOverflow);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeFlangerTelemetry {
    pub last_delay_offset_samples_l: f32,
    pub last_delay_offset_samples_r: f32,
    pub through_zero_crossings: u64,
    pub peak_output: f32,
    pub is_at_zero_flange: bool,
    pub latency_samples: usize,
}

impl Default for TapeFlangerTelemetry {
    fn default() -> Self {
        Self {
            last_delay_offset_samples_l: 0.0,
            last_delay_offset_samples_r: 0.0,
            through_zero_crossings: 0,
            peak_output: 0.0,
            is_at_zero_flange: false,
            latency_samples: 0,
        }
    }
}

#[derive(Debug, Clone)]
struct DelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
}

impl DelayLine {
    const fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        for slot in &mut self.buffer {
            *slot = 0.0;
        }
        self.write_idx = 0;
    }

    #[inline]
    fn write(&mut self, sample: f32) {
        self.buffer[self.write_idx] = sample;
        self.write_idx = (self.write_idx + 1) & DELAY_MASK;
    }

    #[inline]
    fn read_fixed(&self, delay_samples: usize) -> f32 {
        let clamped = if delay_samples < 1 {
            1
        } else if delay_samples >= MAX_DELAY_SAMPLES {
            MAX_DELAY_SAMPLES - 1
        } else {
            delay_samples
        };
        let idx = (self.write_idx + MAX_DELAY_SAMPLES - clamped) & DELAY_MASK;
        self.buffer[idx]
    }

    #[inline]
    fn read_cubic(&self, delay_samples: f32) -> f32 {
        let min_d = 2.0;
        let max_d = (MAX_DELAY_SAMPLES - 3) as f32;
        let clamped = if delay_samples < min_d {
            min_d
        } else if delay_samples > max_d {
            max_d
        } else {
            delay_samples
        };
        let int_part = floor_f32(clamped);
        let frac = clamped - int_part;
        let base_delay = int_part as usize;

        let idx_m1 = (self.write_idx + MAX_DELAY_SAMPLES - (base_delay - 1)) & DELAY_MASK;
        let idx_0 = (self.write_idx + MAX_DELAY_SAMPLES - base_delay) & DELAY_MASK;
        let idx_p1 = (self.write_idx + MAX_DELAY_SAMPLES - (base_delay + 1)) & DELAY_MASK;
        let idx_p2 = (self.write_idx + MAX_DELAY_SAMPLES - (base_delay + 2)) & DELAY_MASK;

        let ym1 = self.buffer[idx_m1];
        let y0 = self.buffer[idx_0];
        let yp1 = self.buffer[idx_p1];
        let yp2 = self.buffer[idx_p2];

        let c0 = y0;
        let c1 = 0.5 * (yp1 - ym1);
        let c2 = ym1 - 2.5 * y0 + 2.0 * yp1 - 0.5 * yp2;
        let c3 = 0.5 * (yp2 - ym1) + 1.5 * (y0 - yp1);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLp {
    state: f32,
}

impl OnePoleLp {
    const fn new() -> Self {
        Self { state: 0.0 }
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32, coeff: f32) -> f32 {
        self.state = flush_denormal(self.state + coeff * (input - self.state));
        self.state
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    prev_in: f32,
    prev_out: f32,
}

impl DcBlocker {
    const fn new() -> Self {
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let out = flush_denormal(input - self.prev_in + DC_BLOCKER_R * self.prev_out);
        self.prev_in = input;
        self.prev_out = out;
        out
    }
}

#[derive(Debug, Clone)]
pub struct TapeFlangerThroughZeroDsp {
    config: TapeFlangerConfig,
    delay_l: DelayLine,
    delay_r: DelayLine,
    lfo_phase: f32,
    feedback_lp_l: OnePoleLp,
    feedback_lp_r: OnePoleLp,
    dc_l: DcBlocker,
    dc_r: DcBlocker,
    feedback_state_l: f32,
    feedback_state_r: f32,
    smooth_mix: f32,
    smooth_feedback: f32,
    smooth_manual: f32,
    smooth_depth_samples: f32,
    prev_offset_sign_l: i8,
    telemetry: TapeFlangerTelemetry,
    smooth_coeff: f32,
    damping_coeff: f32,
    output_trim_lin: f32,
    center_delay_samples: usize,
}

impl TapeFlangerThroughZeroDsp {
    pub fn new(config: TapeFlangerConfig) -> Result<Self, TapeFlangerError> {
        config.validate()?;
        let mut engine = Self {
            config,
            delay_l: DelayLine::new(),
            delay_r: DelayLine::new(),
            lfo_phase: 0.0,
            feedback_lp_l: OnePoleLp::new(),
            feedback_lp_r: OnePoleLp::new(),
            dc_l: DcBlocker::new(),
            dc_r: DcBlocker::new(),
            feedback_state_l: 0.0,
            feedback_state_r: 0.0,
            smooth_mix: config.mix,
            smooth_feedback: config.feedback,
            smooth_manual: config.manual_offset,
            smooth_depth_samples: config.depth_ms * 0.001 * config.sample_rate_hz,
            prev_offset_sign_l: 0,
            telemetry: TapeFlangerTelemetry::default(),
            smooth_coeff: 1.0,
            damping_coeff: 1.0,
            output_trim_lin: 1.0,
            center_delay_samples: 0,
        };
        engine.recompute_derived();
        engine.telemetry.latency_samples = engine.center_delay_samples;
        Ok(engine)
    }

    pub fn from_preset(
        preset: TapeFlangerPreset,
        sample_rate_hz: f32,
    ) -> Result<Self, TapeFlangerError> {
        let mut cfg = config_for_preset(preset);
        cfg.sample_rate_hz = sample_rate_hz;
        Self::new(cfg)
    }

    pub fn config(&self) -> TapeFlangerConfig {
        self.config
    }

    pub fn set_config(&mut self, config: TapeFlangerConfig) -> Result<(), TapeFlangerError> {
        config.validate()?;
        self.config = config;
        self.recompute_derived();
        self.telemetry.latency_samples = self.center_delay_samples;
        Ok(())
    }

    pub fn latency_samples(&self) -> usize {
        self.center_delay_samples
    }

    pub fn telemetry(&self) -> TapeFlangerTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.delay_l.reset();
        self.delay_r.reset();
        self.lfo_phase = 0.0;
        self.feedback_lp_l.reset();
        self.feedback_lp_r.reset();
        self.dc_l.reset();
        self.dc_r.reset();
        self.feedback_state_l = 0.0;
        self.feedback_state_r = 0.0;
        self.smooth_mix = self.config.mix;
        self.smooth_feedback = self.config.feedback;
        self.smooth_manual = self.config.manual_offset;
        self.smooth_depth_samples = self.config.depth_ms * 0.001 * self.config.sample_rate_hz;
        self.prev_offset_sign_l = 0;
        self.telemetry = TapeFlangerTelemetry {
            last_delay_offset_samples_l: 0.0,
            last_delay_offset_samples_r: 0.0,
            through_zero_crossings: 0,
            peak_output: 0.0,
            is_at_zero_flange: false,
            latency_samples: self.center_delay_samples,
        };
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        if self.config.bypass {
            let out_l = in_l * self.output_trim_lin;
            let out_r = in_r * self.output_trim_lin;
            let peak = max_f32(abs_f32(out_l), abs_f32(out_r));
            if peak > self.telemetry.peak_output {
                self.telemetry.peak_output = peak;
            }
            return (out_l, out_r);
        }

        let target_depth_samples = self.config.depth_ms * 0.001 * self.config.sample_rate_hz;
        self.smooth_mix = flush_denormal(
            self.smooth_mix + self.smooth_coeff * (self.config.mix - self.smooth_mix),
        );
        self.smooth_feedback = flush_denormal(
            self.smooth_feedback
                + self.smooth_coeff * (self.config.feedback - self.smooth_feedback),
        );
        self.smooth_manual = flush_denormal(
            self.smooth_manual
                + self.smooth_coeff * (self.config.manual_offset - self.smooth_manual),
        );
        self.smooth_depth_samples = flush_denormal(
            self.smooth_depth_samples
                + self.smooth_coeff * (target_depth_samples - self.smooth_depth_samples),
        );

        let phase_l = self.lfo_phase;
        let phase_r = wrap_phase_unit(self.lfo_phase + self.config.stereo_phase_deg / 360.0);
        let lfo_l = eval_lfo(self.config.waveform, phase_l);
        let lfo_r = eval_lfo(self.config.waveform, phase_r);

        let phase_inc = self.config.rate_hz / self.config.sample_rate_hz;
        self.lfo_phase = wrap_phase_unit(self.lfo_phase + phase_inc);

        let center_f = self.center_delay_samples as f32;
        let offset_l = clamp_f32(
            (lfo_l + self.smooth_manual) * self.smooth_depth_samples,
            -(center_f - 2.0),
            (MAX_DELAY_SAMPLES as f32) - center_f - 3.0,
        );
        let offset_r = clamp_f32(
            (lfo_r + self.smooth_manual) * self.smooth_depth_samples,
            -(center_f - 2.0),
            (MAX_DELAY_SAMPLES as f32) - center_f - 3.0,
        );

        let cross = self.config.cross_feedback;
        let self_fb = 1.0 - cross;
        let fb_in_l = self.feedback_state_l * self_fb + self.feedback_state_r * cross;
        let fb_in_r = self.feedback_state_r * self_fb + self.feedback_state_l * cross;

        let write_l = apply_tape_saturation(
            in_l + fb_in_l * self.smooth_feedback,
            self.config.tape_drive,
        );
        let write_r = apply_tape_saturation(
            in_r + fb_in_r * self.smooth_feedback,
            self.config.tape_drive,
        );

        self.delay_l.write(flush_denormal(write_l));
        self.delay_r.write(flush_denormal(write_r));

        let ref_l = self.delay_l.read_fixed(self.center_delay_samples);
        let ref_r = self.delay_r.read_fixed(self.center_delay_samples);

        let var_delay_l = center_f + offset_l;
        let var_delay_r = center_f + offset_r;
        let wet_l = if abs_f32(offset_l) <= 1.0e-5 {
            ref_l
        } else {
            self.delay_l.read_cubic(var_delay_l)
        };
        let wet_r = if abs_f32(offset_r) <= 1.0e-5 {
            ref_r
        } else {
            self.delay_r.read_cubic(var_delay_r)
        };

        let damped_l = self.feedback_lp_l.process(wet_l, self.damping_coeff);
        let damped_r = self.feedback_lp_r.process(wet_r, self.damping_coeff);
        self.feedback_state_l = self.dc_l.process(damped_l);
        self.feedback_state_r = self.dc_r.process(damped_r);

        let polarity_sign = match self.config.polarity {
            FlangerPolarity::Positive => 1.0,
            FlangerPolarity::Inverted => -1.0,
        };

        let flanged_l = 0.5 * (ref_l + polarity_sign * wet_l);
        let flanged_r = 0.5 * (ref_r + polarity_sign * wet_r);

        let dry_gain = 1.0 - self.smooth_mix;
        let wet_gain = self.smooth_mix;
        let out_l =
            sanitize_sample((ref_l * dry_gain + flanged_l * wet_gain) * self.output_trim_lin);
        let out_r =
            sanitize_sample((ref_r * dry_gain + flanged_r * wet_gain) * self.output_trim_lin);

        let curr_sign_l: i8 = if offset_l > ZERO_FLANGE_EPS_SAMPLES {
            1
        } else if offset_l < -ZERO_FLANGE_EPS_SAMPLES {
            -1
        } else {
            0
        };
        if self.prev_offset_sign_l != 0
            && curr_sign_l != 0
            && curr_sign_l != self.prev_offset_sign_l
        {
            self.telemetry.through_zero_crossings =
                self.telemetry.through_zero_crossings.saturating_add(1);
        }
        if curr_sign_l != 0 {
            self.prev_offset_sign_l = curr_sign_l;
        }

        self.telemetry.last_delay_offset_samples_l = offset_l;
        self.telemetry.last_delay_offset_samples_r = offset_r;
        self.telemetry.is_at_zero_flange = abs_f32(offset_l) <= ZERO_FLANGE_EPS_SAMPLES;
        let peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        if peak > self.telemetry.peak_output {
            self.telemetry.peak_output = peak;
        }

        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TapeFlangerError> {
        if left.len() != right.len() {
            return Err(TapeFlangerError::MismatchedChannelLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), TapeFlangerError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(TapeFlangerError::OddInterleavedLength);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (out_l, out_r) = self.process_sample(buffer[idx], buffer[idx + 1]);
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }

    fn recompute_derived(&mut self) {
        let sr = self.config.sample_rate_hz;
        let raw_center = (self.config.center_delay_ms * 0.001 * sr) as usize;
        self.center_delay_samples = if raw_center < 2 {
            2
        } else if raw_center >= MAX_DELAY_SAMPLES - 4 {
            MAX_DELAY_SAMPLES - 4
        } else {
            raw_center
        };

        let smooth_samples = max_f32(1.0, SMOOTH_TAU_MS * 0.001 * sr);
        self.smooth_coeff = clamp_f32(1.0 - exp_neg_approx(1.0 / smooth_samples), 0.0, 1.0);

        let nyquist = 0.45 * sr;
        let cutoff = clamp_f32(self.config.feedback_damping_hz, MIN_DAMPING_HZ, nyquist);
        let omega = TAU_F32 * cutoff / sr;
        self.damping_coeff = clamp_f32(1.0 - exp_neg_approx(omega), 0.0, 1.0);

        self.output_trim_lin = db_to_linear_approx(self.config.output_trim_db);
    }
}

pub const fn max_delay_samples() -> usize {
    MAX_DELAY_SAMPLES
}

pub const fn default_sample_rate_hz() -> f32 {
    DEFAULT_SAMPLE_RATE_HZ
}

pub fn config_for_preset(preset: TapeFlangerPreset) -> TapeFlangerConfig {
    match preset {
        TapeFlangerPreset::ClassicThroughZero => TapeFlangerConfig {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            rate_hz: 0.25,
            depth_ms: 2.2,
            center_delay_ms: 4.0,
            manual_offset: 0.0,
            feedback: 0.25,
            cross_feedback: 0.1,
            feedback_damping_hz: 7000.0,
            stereo_phase_deg: 90.0,
            mix: 1.0,
            tape_drive: 1.2,
            output_trim_db: 0.0,
            waveform: TapeLfoWaveform::Sine,
            polarity: FlangerPolarity::Inverted,
            bypass: false,
        },
        TapeFlangerPreset::JetSweep => TapeFlangerConfig {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            rate_hz: 0.18,
            depth_ms: 3.5,
            center_delay_ms: 5.5,
            manual_offset: 0.0,
            feedback: 0.82,
            cross_feedback: 0.35,
            feedback_damping_hz: 9500.0,
            stereo_phase_deg: 180.0,
            mix: 0.85,
            tape_drive: 2.8,
            output_trim_db: -1.5,
            waveform: TapeLfoWaveform::Triangle,
            polarity: FlangerPolarity::Positive,
            bypass: false,
        },
        TapeFlangerPreset::StereoRibbon => TapeFlangerConfig {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            rate_hz: 0.42,
            depth_ms: 1.8,
            center_delay_ms: 3.8,
            manual_offset: 0.0,
            feedback: -0.45,
            cross_feedback: 0.5,
            feedback_damping_hz: 5200.0,
            stereo_phase_deg: 120.0,
            mix: 0.7,
            tape_drive: 1.6,
            output_trim_db: 0.0,
            waveform: TapeLfoWaveform::TapeWowDrift,
            polarity: FlangerPolarity::Inverted,
            bypass: false,
        },
        TapeFlangerPreset::SubtleDoubleTrack => TapeFlangerConfig {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            rate_hz: 0.55,
            depth_ms: 0.9,
            center_delay_ms: 6.5,
            manual_offset: 0.25,
            feedback: 0.08,
            cross_feedback: 0.05,
            feedback_damping_hz: 4500.0,
            stereo_phase_deg: 90.0,
            mix: 0.45,
            tape_drive: 0.8,
            output_trim_db: 0.0,
            waveform: TapeLfoWaveform::TapeWowDrift,
            polarity: FlangerPolarity::Positive,
            bypass: false,
        },
    }
}

pub fn compute_comb_notch_hz(
    delay_offset_samples: f32,
    sample_rate_hz: f32,
    polarity: FlangerPolarity,
) -> f32 {
    let dt = abs_f32(delay_offset_samples);
    if !dt.is_finite() || !sample_rate_hz.is_finite() || dt <= 1.0e-5 || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    match polarity {
        FlangerPolarity::Positive => sample_rate_hz / (2.0 * dt),
        FlangerPolarity::Inverted => sample_rate_hz / dt,
    }
}

#[inline]
fn eval_lfo(waveform: TapeLfoWaveform, phase_unit: f32) -> f32 {
    let p = wrap_phase_unit(phase_unit);
    match waveform {
        TapeLfoWaveform::Sine => sin_unit(p),
        TapeLfoWaveform::Triangle => {
            let tri = if p < 0.25 {
                4.0 * p
            } else if p < 0.75 {
                2.0 - 4.0 * p
            } else {
                4.0 * p - 4.0
            };
            clamp_f32(tri, -1.0, 1.0)
        }
        TapeLfoWaveform::TapeWowDrift => {
            let base = sin_unit(p);
            let wow = 0.14 * sin_unit(wrap_phase_unit(p * 2.0 + 0.13));
            let flutter = 0.05 * sin_unit(wrap_phase_unit(p * 3.0 + 0.37));
            clamp_f32((base + wow + flutter) / 1.19, -1.0, 1.0)
        }
    }
}

#[inline]
fn apply_tape_saturation(sample: f32, drive: f32) -> f32 {
    let clean = sanitize_sample(sample);
    if drive <= 1.0e-5 {
        return clean;
    }
    let gain = 1.0 + drive * 0.5;
    let norm = tanh_approx(gain);
    if norm <= 1.0e-6 {
        return clean;
    }
    tanh_approx(clean * gain) / norm
}

#[inline]
fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

#[inline]
fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() {
        flush_denormal(x)
    } else {
        0.0
    }
}

#[inline]
fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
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
fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if f > x { f - 1.0 } else { f }
}

#[inline]
fn wrap_phase_unit(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase - floor_f32(phase);
    if wrapped >= 1.0 {
        0.0
    } else if wrapped < 0.0 {
        wrapped + 1.0
    } else {
        wrapped
    }
}

#[inline]
fn sin_unit(phase_unit: f32) -> f32 {
    let p = wrap_phase_unit(phase_unit);
    let (quad, sign) = if p < 0.25 {
        (p, 1.0)
    } else if p < 0.5 {
        (0.5 - p, 1.0)
    } else if p < 0.75 {
        (p - 0.5, -1.0)
    } else {
        (1.0 - p, -1.0)
    };
    let x = quad * TAU_F32;
    let x2 = x * x;
    let poly = 1.0 - x2 * (0.166_666_67 - x2 * (0.008_333_334 - x2 * 0.000_198_412_7));
    clamp_f32(sign * x * poly, -1.0, 1.0)
}

#[inline]
fn tanh_approx(x: f32) -> f32 {
    if x <= -3.0 {
        return -1.0;
    }
    if x >= 3.0 {
        return 1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

#[inline]
fn exp_neg_approx(x: f32) -> f32 {
    if x <= 0.0 {
        return 1.0;
    }
    if x >= 20.0 {
        return 0.0;
    }
    let t = 1.0 + x * 0.0625;
    let t2 = t * t;
    let t4 = t2 * t2;
    let t8 = t4 * t4;
    let t16 = t8 * t8;
    1.0 / t16
}

#[inline]
fn db_to_linear_approx(db: f32) -> f32 {
    let y = db * LN10_OVER_20;
    exp_f32_approx(y)
}

#[inline]
fn exp_f32_approx(x: f32) -> f32 {
    if x <= -40.0 {
        return 0.0;
    }
    if x >= 40.0 {
        return 2.353_852_7e17;
    }
    let k_f = floor_f32(x / LN2_F32 + 0.5);
    let k = k_f as i32;
    let r = x - k_f * LN2_F32;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let exp_r = 1.0 + r + 0.5 * r2 + r3 * 0.166_666_67 + r4 * 0.041_666_668 + r5 * 0.008_333_334;
    let pow2 = f32::from_bits(((k + 127) as u32) << 23);
    exp_r * pow2
}

#[cfg(test)]
mod tests;
