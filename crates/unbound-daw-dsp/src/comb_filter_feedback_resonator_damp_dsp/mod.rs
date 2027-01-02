#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_DELAY_LINE_LEN: usize = 8192;
const DELAY_LINE_MASK: usize = MAX_DELAY_LINE_LEN - 1;
const MIN_DELAY_SAMPLES: f32 = 2.0;
const MAX_USABLE_DELAY_SAMPLES: f32 = 8184.0;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MIN_FREQUENCY_HZ: f32 = 12.0;
const MAX_FEEDBACK_ABS: f32 = 0.995;
const MAX_FEEDFORWARD_ABS: f32 = 2.0;
const MAX_DETUNE_CENTS: f32 = 50.0;
const MAX_CROSS_FEEDBACK: f32 = 0.5;
const MAX_DRIVE: f32 = 8.0;
const MIN_DRIVE: f32 = 0.25;
const MAX_CEILING: f32 = 4.0;
const MIN_CEILING: f32 = 0.1;
const MAX_OUTPUT_GAIN: f32 = 4.0;
const MAX_SMOOTHING_MS: f32 = 250.0;
const MIN_MIDI_NOTE: f32 = 0.0;
const MAX_MIDI_NOTE: f32 = 127.0;
const MIN_A4_HZ: f32 = 400.0;
const MAX_A4_HZ: f32 = 480.0;
const PI_F32: f32 = core::f32::consts::PI;
const TAU_F32: f32 = core::f32::consts::TAU;
const LN_2_F32: f32 = core::f32::consts::LN_2;
const LOG2_E_F32: f32 = core::f32::consts::LOG2_E;
const LN_1000_F32: f32 = 6.907_755_4;
const EPSILON_F32: f32 = 1.0e-12;
const DENORMAL_GUARD_F32: f32 = 1.0e-24;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CombError {
    InvalidSampleRate,
    InvalidDelaySamples,
    InvalidFrequency,
    InvalidMidiNote,
    InvalidReferencePitch,
    InvalidFeedbackGain,
    InvalidFeedforwardGain,
    InvalidDampingCutoff,
    InvalidDcBlockerCutoff,
    InvalidStereoDetune,
    InvalidCrossFeedback,
    InvalidMixRatio,
    InvalidOutputGain,
    InvalidDrive,
    InvalidCeiling,
    InvalidSmoothingTime,
    InvalidRt60,
    InvalidBufferLength,
}

impl CombError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限正数且处于支持范围内",
            Self::InvalidDelaySamples => "延迟采样数无效：超出环形缓冲容量或低于最小插值下限",
            Self::InvalidFrequency => "谐振频率无效：必须高于最低基频且低于奈奎斯特上限",
            Self::InvalidMidiNote => "音符编号无效：必须为有限值且处于有效音域内",
            Self::InvalidReferencePitch => "标准参考音高无效：必须处于允许的标准调音范围内",
            Self::InvalidFeedbackGain => "反馈增益无效：必须为有限值且绝对值低于稳定上限",
            Self::InvalidFeedforwardGain => "前馈增益无效：必须为有限值且处于允许范围内",
            Self::InvalidDampingCutoff => "高频阻尼截止频率无效：必须大于零且低于奈奎斯特频率",
            Self::InvalidDcBlockerCutoff => "直流隔直截止频率无效：必须大于零且低于奈奎斯特频率",
            Self::InvalidStereoDetune => "立体声微失谐参数无效：超出允许音分范围",
            Self::InvalidCrossFeedback => "立体声交叉反馈无效：必须处于零到稳定上限之间",
            Self::InvalidMixRatio => "干湿比无效：必须处于零到一之间",
            Self::InvalidOutputGain => "输出增益无效：必须处于零到最大增益上限之间",
            Self::InvalidDrive => "饱和驱动量无效：必须为有限正数且处于允许范围内",
            Self::InvalidCeiling => "限幅天花板无效：必须为有限正数且处于允许范围内",
            Self::InvalidSmoothingTime => "参数平滑时间无效：必须为非负有限值且不超过上限",
            Self::InvalidRt60 => "混响衰减时间无效：必须为有限正数",
            Self::InvalidBufferLength => "音频缓冲长度无效：输入与输出或左右声道长度不一致",
        }
    }
}

impl fmt::Display for CombError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CombTopology {
    Feedforward,
    Feedback,
    DualBidirectional,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FeedbackPolarity {
    Positive,
    Negative,
}

impl FeedbackPolarity {
    pub fn sign(self) -> f32 {
        match self {
            Self::Positive => 1.0,
            Self::Negative => -1.0,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum InterpolationMode {
    ThiranAllpassFirstOrder,
    CubicHermite,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SaturationMode {
    Bypass,
    SoftTanh,
    CubicSoftClip,
    HardGuard,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum TuningMode {
    FrequencyHz(f32),
    MidiNote { note: f32, a4_hz: f32 },
    DelaySamples(f32),
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct CombStereoConfig {
    pub sample_rate_hz: f32,
    pub topology: CombTopology,
    pub polarity: FeedbackPolarity,
    pub interpolation: InterpolationMode,
    pub saturation: SaturationMode,
    pub tuning: TuningMode,
    pub feedforward_gain: f32,
    pub feedback_gain: f32,
    pub damping_cutoff_hz: f32,
    pub dc_blocker_cutoff_hz: f32,
    pub dc_blocker_enabled: bool,
    pub saturation_drive: f32,
    pub saturation_ceiling: f32,
    pub stereo_detune_cents: f32,
    pub stereo_cross_feedback: f32,
    pub invert_right_polarity: bool,
    pub dry_wet_mix: f32,
    pub output_gain: f32,
    pub smoothing_ms: f32,
}

impl CombStereoConfig {
    pub fn default_at(sample_rate_hz: f32) -> Result<Self, CombError> {
        validate_sample_rate(sample_rate_hz)?;
        let nyquist = 0.5 * sample_rate_hz;
        let damping = min_f32(8000.0, nyquist * 0.45);
        let cfg = Self {
            sample_rate_hz,
            topology: CombTopology::Feedback,
            polarity: FeedbackPolarity::Positive,
            interpolation: InterpolationMode::ThiranAllpassFirstOrder,
            saturation: SaturationMode::SoftTanh,
            tuning: TuningMode::FrequencyHz(220.0),
            feedforward_gain: 0.7,
            feedback_gain: 0.85,
            damping_cutoff_hz: damping,
            dc_blocker_cutoff_hz: 20.0,
            dc_blocker_enabled: true,
            saturation_drive: 1.0,
            saturation_ceiling: 1.0,
            stereo_detune_cents: 6.0,
            stereo_cross_feedback: 0.0,
            invert_right_polarity: false,
            dry_wet_mix: 1.0,
            output_gain: 1.0,
            smoothing_ms: 8.0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), CombError> {
        validate_sample_rate(self.sample_rate_hz)?;
        let nyquist = 0.5 * self.sample_rate_hz;

        let base_delay = resolve_tuning_to_delay(self.tuning, self.sample_rate_hz)?;
        validate_delay_samples(base_delay)?;

        if !self.feedforward_gain.is_finite()
            || abs_f32(self.feedforward_gain) > MAX_FEEDFORWARD_ABS
        {
            return Err(CombError::InvalidFeedforwardGain);
        }
        if !self.feedback_gain.is_finite()
            || self.feedback_gain < 0.0
            || self.feedback_gain > MAX_FEEDBACK_ABS
        {
            return Err(CombError::InvalidFeedbackGain);
        }
        if !self.damping_cutoff_hz.is_finite()
            || self.damping_cutoff_hz <= 0.0
            || self.damping_cutoff_hz >= nyquist
        {
            return Err(CombError::InvalidDampingCutoff);
        }
        if !self.dc_blocker_cutoff_hz.is_finite()
            || self.dc_blocker_cutoff_hz <= 0.0
            || self.dc_blocker_cutoff_hz >= nyquist * 0.25
        {
            return Err(CombError::InvalidDcBlockerCutoff);
        }
        if !self.stereo_detune_cents.is_finite()
            || abs_f32(self.stereo_detune_cents) > MAX_DETUNE_CENTS
        {
            return Err(CombError::InvalidStereoDetune);
        }
        if !self.stereo_cross_feedback.is_finite()
            || self.stereo_cross_feedback < 0.0
            || self.stereo_cross_feedback > MAX_CROSS_FEEDBACK
        {
            return Err(CombError::InvalidCrossFeedback);
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(CombError::InvalidMixRatio);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < 0.0
            || self.output_gain > MAX_OUTPUT_GAIN
        {
            return Err(CombError::InvalidOutputGain);
        }
        if !self.saturation_drive.is_finite()
            || self.saturation_drive < MIN_DRIVE
            || self.saturation_drive > MAX_DRIVE
        {
            return Err(CombError::InvalidDrive);
        }
        if !self.saturation_ceiling.is_finite()
            || self.saturation_ceiling < MIN_CEILING
            || self.saturation_ceiling > MAX_CEILING
        {
            return Err(CombError::InvalidCeiling);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(CombError::InvalidSmoothingTime);
        }

        let (delay_l, delay_r) = compute_stereo_delays(base_delay, self.stereo_detune_cents);
        validate_delay_samples(delay_l)?;
        validate_delay_samples(delay_r)?;

        Ok(())
    }

    pub fn resolved_stereo_delays(&self) -> Result<(f32, f32), CombError> {
        let base = resolve_tuning_to_delay(self.tuning, self.sample_rate_hz)?;
        let (delay_l, delay_r) = compute_stereo_delays(base, self.stereo_detune_cents);
        validate_delay_samples(delay_l)?;
        validate_delay_samples(delay_r)?;
        Ok((delay_l, delay_r))
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct CombTelemetry {
    pub left_delay_samples: f32,
    pub right_delay_samples: f32,
    pub left_peak: f32,
    pub right_peak: f32,
    pub left_loop_peak: f32,
    pub right_loop_peak: f32,
    pub divergence_guard_trips: u64,
}

#[derive(Copy, Clone, Debug)]
struct ParameterSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl ParameterSmoother {
    fn new(initial: f32, smoothing_ms: f32, sample_rate_hz: f32) -> Self {
        let coeff = smoothing_coeff(smoothing_ms, sample_rate_hz);
        Self {
            current: initial,
            target: initial,
            coeff,
        }
    }

    fn set_smoothing(&mut self, smoothing_ms: f32, sample_rate_hz: f32) {
        self.coeff = smoothing_coeff(smoothing_ms, sample_rate_hz);
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn snap(&mut self, value: f32) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f32 {
        if self.coeff <= 0.0 {
            self.current = self.target;
            return self.current;
        }
        let delta = self.target - self.current;
        if abs_f32(delta) <= 1.0e-7 {
            self.current = self.target;
        } else {
            self.current = self.target - self.coeff * delta;
        }
        self.current
    }

    fn current(&self) -> f32 {
        self.current
    }
}

#[derive(Copy, Clone, Debug)]
pub struct OnePoleLowpassDamper {
    coeff: f32,
    state: f32,
}

impl OnePoleLowpassDamper {
    pub fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Result<Self, CombError> {
        validate_sample_rate(sample_rate_hz)?;
        if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= 0.5 * sample_rate_hz {
            return Err(CombError::InvalidDampingCutoff);
        }
        let coeff = exp_f32(-TAU_F32 * cutoff_hz / sample_rate_hz);
        Ok(Self {
            coeff: clamp_f32(coeff, 0.0, 0.9999),
            state: 0.0,
        })
    }

    pub fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) -> Result<(), CombError> {
        validate_sample_rate(sample_rate_hz)?;
        if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= 0.5 * sample_rate_hz {
            return Err(CombError::InvalidDampingCutoff);
        }
        self.coeff = clamp_f32(exp_f32(-TAU_F32 * cutoff_hz / sample_rate_hz), 0.0, 0.9999);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.state = 0.0;
    }

    pub fn coefficient(&self) -> f32 {
        self.coeff
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let clean = sanitize_sample(input);
        let next = (1.0 - self.coeff) * clean + self.coeff * self.state;
        self.state = flush_denormal(next);
        self.state
    }

    pub fn magnitude_at_hz(&self, freq_hz: f32, sample_rate_hz: f32) -> f32 {
        let omega = TAU_F32 * freq_hz / sample_rate_hz;
        let a = self.coeff;
        let num = 1.0 - a;
        let denom_sq = 1.0 + a * a - 2.0 * a * cos_f32(omega);
        num / sqrt_f32(max_f32(denom_sq, EPSILON_F32))
    }
}

#[derive(Copy, Clone, Debug)]
pub struct DcBlocker {
    pole: f32,
    prev_in: f32,
    prev_out: f32,
}

impl DcBlocker {
    pub fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Result<Self, CombError> {
        validate_sample_rate(sample_rate_hz)?;
        if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= 0.25 * sample_rate_hz {
            return Err(CombError::InvalidDcBlockerCutoff);
        }
        let pole = clamp_f32(exp_f32(-TAU_F32 * cutoff_hz / sample_rate_hz), 0.85, 0.9998);
        Ok(Self {
            pole,
            prev_in: 0.0,
            prev_out: 0.0,
        })
    }

    pub fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) -> Result<(), CombError> {
        validate_sample_rate(sample_rate_hz)?;
        if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= 0.25 * sample_rate_hz {
            return Err(CombError::InvalidDcBlockerCutoff);
        }
        self.pole = clamp_f32(exp_f32(-TAU_F32 * cutoff_hz / sample_rate_hz), 0.85, 0.9998);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    pub fn pole(&self) -> f32 {
        self.pole
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let clean = sanitize_sample(input);
        let gain_comp = 0.5 * (1.0 + self.pole);
        let out = gain_comp * (clean - self.prev_in) + self.pole * self.prev_out;
        self.prev_in = clean;
        self.prev_out = flush_denormal(out);
        self.prev_out
    }
}

#[derive(Copy, Clone, Debug)]
pub struct FeedbackSaturator {
    mode: SaturationMode,
    drive: f32,
    ceiling: f32,
    energy_env: f32,
    guard_trips: u64,
}

impl FeedbackSaturator {
    pub fn new(mode: SaturationMode, drive: f32, ceiling: f32) -> Result<Self, CombError> {
        if !drive.is_finite() || drive < MIN_DRIVE || drive > MAX_DRIVE {
            return Err(CombError::InvalidDrive);
        }
        if !ceiling.is_finite() || ceiling < MIN_CEILING || ceiling > MAX_CEILING {
            return Err(CombError::InvalidCeiling);
        }
        Ok(Self {
            mode,
            drive,
            ceiling,
            energy_env: 0.0,
            guard_trips: 0,
        })
    }

    pub fn configure(
        &mut self,
        mode: SaturationMode,
        drive: f32,
        ceiling: f32,
    ) -> Result<(), CombError> {
        if !drive.is_finite() || drive < MIN_DRIVE || drive > MAX_DRIVE {
            return Err(CombError::InvalidDrive);
        }
        if !ceiling.is_finite() || ceiling < MIN_CEILING || ceiling > MAX_CEILING {
            return Err(CombError::InvalidCeiling);
        }
        self.mode = mode;
        self.drive = drive;
        self.ceiling = ceiling;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.energy_env = 0.0;
        self.guard_trips = 0;
    }

    pub fn guard_trips(&self) -> u64 {
        self.guard_trips
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        if !input.is_finite() {
            self.guard_trips = self.guard_trips.saturating_add(1);
            return 0.0;
        }
        let inv_ceiling = 1.0 / self.ceiling;
        let driven = input * self.drive * inv_ceiling;
        let shaped = match self.mode {
            SaturationMode::Bypass => input,
            SaturationMode::SoftTanh => fast_tanh_f32(driven) * self.ceiling,
            SaturationMode::CubicSoftClip => cubic_soft_clip_f32(driven) * self.ceiling,
            SaturationMode::HardGuard => clamp_f32(driven, -1.0, 1.0) * self.ceiling,
        };

        let abs_val = abs_f32(shaped);
        self.energy_env = 0.995 * self.energy_env + 0.005 * abs_val;
        let hard_limit = self.ceiling * 2.0;
        if abs_val > hard_limit || self.energy_env > self.ceiling * 1.5 {
            self.guard_trips = self.guard_trips.saturating_add(1);
            let scale = self.ceiling / max_f32(abs_val, self.ceiling);
            return flush_denormal(shaped * scale);
        }
        flush_denormal(shaped)
    }
}

#[derive(Clone, Debug)]
pub struct FractionalDelayLine {
    buffer: [f32; MAX_DELAY_LINE_LEN],
    write_index: usize,
    allpass_prev_in: f32,
    allpass_prev_out: f32,
}

impl FractionalDelayLine {
    pub fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_LINE_LEN],
            write_index: 0,
            allpass_prev_in: 0.0,
            allpass_prev_out: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_index = 0;
        self.allpass_prev_in = 0.0;
        self.allpass_prev_out = 0.0;
    }

    pub fn write(&mut self, sample: f32) {
        self.buffer[self.write_index] = sanitize_sample(sample);
        self.write_index = (self.write_index + 1) & DELAY_LINE_MASK;
    }

    pub fn read_integer(&self, delay_samples: usize) -> f32 {
        let clamped = delay_samples.clamp(1, MAX_DELAY_LINE_LEN - 1);
        let idx = (self.write_index + MAX_DELAY_LINE_LEN - clamped) & DELAY_LINE_MASK;
        self.buffer[idx]
    }

    pub fn read_fractional(&mut self, delay_samples: f32, mode: InterpolationMode) -> f32 {
        let clamped = clamp_f32(delay_samples, MIN_DELAY_SAMPLES, MAX_USABLE_DELAY_SAMPLES);
        match mode {
            InterpolationMode::ThiranAllpassFirstOrder => self.read_thiran_first_order(clamped),
            InterpolationMode::CubicHermite => self.read_cubic_hermite(clamped),
        }
    }

    fn read_thiran_first_order(&mut self, delay_samples: f32) -> f32 {
        let int_part_f = floor_f32(delay_samples - 0.5);
        let int_delay = (int_part_f as usize).clamp(1, MAX_DELAY_LINE_LEN - 2);
        let frac_delta = delay_samples - (int_delay as f32);
        let eta = (1.0 - frac_delta) / (1.0 + frac_delta);
        let x_n = self.read_integer(int_delay);
        let y_n = eta * x_n + self.allpass_prev_in - eta * self.allpass_prev_out;
        self.allpass_prev_in = x_n;
        self.allpass_prev_out = flush_denormal(y_n);
        self.allpass_prev_out
    }

    fn read_cubic_hermite(&self, delay_samples: f32) -> f32 {
        let int_part_f = floor_f32(delay_samples);
        let int_delay = (int_part_f as usize).clamp(2, MAX_DELAY_LINE_LEN - 3);
        let t = delay_samples - (int_delay as f32);

        let ym1 = self.read_integer(int_delay - 1);
        let y0 = self.read_integer(int_delay);
        let y1 = self.read_integer(int_delay + 1);
        let y2 = self.read_integer(int_delay + 2);

        let c0 = y0;
        let c1 = 0.5 * (y1 - ym1);
        let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
        let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
        flush_denormal(((c3 * t + c2) * t + c1) * t + c0)
    }
}

impl Default for FractionalDelayLine {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
pub struct CombFilterChannel {
    delay_line: FractionalDelayLine,
    damper: OnePoleLowpassDamper,
    dc_blocker: DcBlocker,
    saturator: FeedbackSaturator,
    topology: CombTopology,
    polarity: FeedbackPolarity,
    interpolation: InterpolationMode,
    dc_blocker_enabled: bool,
    delay_smoother: ParameterSmoother,
    ff_smoother: ParameterSmoother,
    fb_smoother: ParameterSmoother,
    mix_smoother: ParameterSmoother,
    output_gain_smoother: ParameterSmoother,
    last_peak: f32,
    last_loop_peak: f32,
}

impl CombFilterChannel {
    pub fn new(
        sample_rate_hz: f32,
        delay_samples: f32,
        config: &CombStereoConfig,
        polarity: FeedbackPolarity,
    ) -> Result<Self, CombError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_delay_samples(delay_samples)?;
        let damper = OnePoleLowpassDamper::new(config.damping_cutoff_hz, sample_rate_hz)?;
        let dc_blocker = DcBlocker::new(config.dc_blocker_cutoff_hz, sample_rate_hz)?;
        let saturator = FeedbackSaturator::new(
            config.saturation,
            config.saturation_drive,
            config.saturation_ceiling,
        )?;

        Ok(Self {
            delay_line: FractionalDelayLine::new(),
            damper,
            dc_blocker,
            saturator,
            topology: config.topology,
            polarity,
            interpolation: config.interpolation,
            dc_blocker_enabled: config.dc_blocker_enabled,
            delay_smoother: ParameterSmoother::new(
                delay_samples,
                config.smoothing_ms,
                sample_rate_hz,
            ),
            ff_smoother: ParameterSmoother::new(
                config.feedforward_gain,
                config.smoothing_ms,
                sample_rate_hz,
            ),
            fb_smoother: ParameterSmoother::new(
                config.feedback_gain,
                config.smoothing_ms,
                sample_rate_hz,
            ),
            mix_smoother: ParameterSmoother::new(
                config.dry_wet_mix,
                config.smoothing_ms,
                sample_rate_hz,
            ),
            output_gain_smoother: ParameterSmoother::new(
                config.output_gain,
                config.smoothing_ms,
                sample_rate_hz,
            ),
            last_peak: 0.0,
            last_loop_peak: 0.0,
        })
    }

    pub fn update_targets(
        &mut self,
        delay_samples: f32,
        config: &CombStereoConfig,
        polarity: FeedbackPolarity,
    ) -> Result<(), CombError> {
        validate_delay_samples(delay_samples)?;
        self.damper
            .set_cutoff(config.damping_cutoff_hz, config.sample_rate_hz)?;
        self.dc_blocker
            .set_cutoff(config.dc_blocker_cutoff_hz, config.sample_rate_hz)?;
        self.saturator.configure(
            config.saturation,
            config.saturation_drive,
            config.saturation_ceiling,
        )?;
        self.topology = config.topology;
        self.polarity = polarity;
        self.interpolation = config.interpolation;
        self.dc_blocker_enabled = config.dc_blocker_enabled;

        self.delay_smoother
            .set_smoothing(config.smoothing_ms, config.sample_rate_hz);
        self.ff_smoother
            .set_smoothing(config.smoothing_ms, config.sample_rate_hz);
        self.fb_smoother
            .set_smoothing(config.smoothing_ms, config.sample_rate_hz);
        self.mix_smoother
            .set_smoothing(config.smoothing_ms, config.sample_rate_hz);
        self.output_gain_smoother
            .set_smoothing(config.smoothing_ms, config.sample_rate_hz);

        self.delay_smoother.set_target(delay_samples);
        self.ff_smoother.set_target(config.feedforward_gain);
        self.fb_smoother.set_target(config.feedback_gain);
        self.mix_smoother.set_target(config.dry_wet_mix);
        self.output_gain_smoother.set_target(config.output_gain);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.delay_line.reset();
        self.damper.reset();
        self.dc_blocker.reset();
        self.saturator.reset();
        self.delay_smoother.snap(self.delay_smoother.target);
        self.ff_smoother.snap(self.ff_smoother.target);
        self.fb_smoother.snap(self.fb_smoother.target);
        self.mix_smoother.snap(self.mix_smoother.target);
        self.output_gain_smoother
            .snap(self.output_gain_smoother.target);
        self.last_peak = 0.0;
        self.last_loop_peak = 0.0;
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let (out, _) = self.process_sample_with_cross(input, 0.0, 0.0);
        out
    }

    pub fn process_sample_with_cross(
        &mut self,
        input: f32,
        cross_in: f32,
        cross_gain: f32,
    ) -> (f32, f32) {
        let clean_in = sanitize_sample(input);
        let clean_cross = sanitize_sample(cross_in);
        let delay = self.delay_smoother.next();
        let ff_gain = self.ff_smoother.next();
        let fb_mag = self.fb_smoother.next();
        let mix = self.mix_smoother.next();
        let out_gain = self.output_gain_smoother.next();

        let delayed = self.delay_line.read_fractional(delay, self.interpolation);
        let damped = self.damper.process_sample(delayed);
        let loop_filtered = if self.dc_blocker_enabled {
            self.dc_blocker.process_sample(damped)
        } else {
            damped
        };
        let signed_fb = self.polarity.sign() * fb_mag;

        let (wet, write_val, feedback_tap) = match self.topology {
            CombTopology::Feedforward => {
                let wet_sig = clean_in + ff_gain * delayed;
                (wet_sig, clean_in, delayed)
            }
            CombTopology::Feedback => {
                let raw_loop = clean_in + signed_fb * loop_filtered + cross_gain * clean_cross;
                let guarded = self.saturator.process_sample(raw_loop);
                (guarded, guarded, loop_filtered)
            }
            CombTopology::DualBidirectional => {
                let raw_loop = clean_in + signed_fb * loop_filtered + cross_gain * clean_cross;
                let guarded = self.saturator.process_sample(raw_loop);
                let wet_sig = guarded + ff_gain * delayed;
                (wet_sig, guarded, loop_filtered)
            }
        };

        self.delay_line.write(write_val);
        let loop_abs = abs_f32(write_val);
        if loop_abs > self.last_loop_peak {
            self.last_loop_peak = loop_abs;
        }

        let blended = (clean_in * (1.0 - mix) + wet * mix) * out_gain;
        let out_abs = abs_f32(blended);
        if out_abs > self.last_peak {
            self.last_peak = out_abs;
        }
        (flush_denormal(blended), flush_denormal(feedback_tap))
    }

    pub fn process_block(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), CombError> {
        if input.len() != output.len() {
            return Err(CombError::InvalidBufferLength);
        }
        for (in_s, out_s) in input.iter().zip(output.iter_mut()) {
            *out_s = self.process_sample(*in_s);
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn current_delay_samples(&self) -> f32 {
        self.delay_smoother.current()
    }

    pub fn last_peak(&self) -> f32 {
        self.last_peak
    }

    pub fn last_loop_peak(&self) -> f32 {
        self.last_loop_peak
    }

    pub fn divergence_guard_trips(&self) -> u64 {
        self.saturator.guard_trips()
    }
}

#[derive(Clone, Debug)]
pub struct StereoCombResonator {
    config: CombStereoConfig,
    left: CombFilterChannel,
    right: CombFilterChannel,
    prev_left_tap: f32,
    prev_right_tap: f32,
}

impl StereoCombResonator {
    pub fn new(config: CombStereoConfig) -> Result<Self, CombError> {
        config.validate()?;
        let (delay_l, delay_r) = config.resolved_stereo_delays()?;
        let right_polarity = if config.invert_right_polarity {
            invert_polarity(config.polarity)
        } else {
            config.polarity
        };
        let left =
            CombFilterChannel::new(config.sample_rate_hz, delay_l, &config, config.polarity)?;
        let right =
            CombFilterChannel::new(config.sample_rate_hz, delay_r, &config, right_polarity)?;
        Ok(Self {
            config,
            left,
            right,
            prev_left_tap: 0.0,
            prev_right_tap: 0.0,
        })
    }

    pub fn config(&self) -> CombStereoConfig {
        self.config
    }

    pub fn reconfigure(&mut self, config: CombStereoConfig) -> Result<(), CombError> {
        config.validate()?;
        let (delay_l, delay_r) = config.resolved_stereo_delays()?;
        let right_polarity = if config.invert_right_polarity {
            invert_polarity(config.polarity)
        } else {
            config.polarity
        };
        self.left
            .update_targets(delay_l, &config, config.polarity)?;
        self.right
            .update_targets(delay_r, &config, right_polarity)?;
        self.config = config;
        Ok(())
    }

    pub fn set_tuning(&mut self, tuning: TuningMode) -> Result<(), CombError> {
        let mut next = self.config;
        next.tuning = tuning;
        self.reconfigure(next)
    }

    pub fn set_feedback_gain(&mut self, feedback_gain: f32) -> Result<(), CombError> {
        let mut next = self.config;
        next.feedback_gain = feedback_gain;
        self.reconfigure(next)
    }

    pub fn set_rt60_seconds(&mut self, rt60_seconds: f32) -> Result<(), CombError> {
        let base_delay = resolve_tuning_to_delay(self.config.tuning, self.config.sample_rate_hz)?;
        let fb = rt60_to_feedback_gain(rt60_seconds, base_delay, self.config.sample_rate_hz)?;
        self.set_feedback_gain(fb)
    }

    pub fn set_damping_cutoff(&mut self, cutoff_hz: f32) -> Result<(), CombError> {
        let mut next = self.config;
        next.damping_cutoff_hz = cutoff_hz;
        self.reconfigure(next)
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.prev_left_tap = 0.0;
        self.prev_right_tap = 0.0;
    }

    pub fn process_stereo_frame(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let cross_gain = self.config.stereo_cross_feedback * self.config.feedback_gain;
        let (left_out, next_left_tap) =
            self.left
                .process_sample_with_cross(left_in, self.prev_right_tap, cross_gain);
        let (right_out, next_right_tap) =
            self.right
                .process_sample_with_cross(right_in, self.prev_left_tap, cross_gain);
        self.prev_left_tap = next_left_tap;
        self.prev_right_tap = next_right_tap;
        (left_out, right_out)
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), CombError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(CombError::InvalidBufferLength);
        }
        for i in 0..len {
            let (l, r) = self.process_stereo_frame(left_in[i], right_in[i]);
            left_out[i] = l;
            right_out[i] = r;
        }
        Ok(())
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), CombError> {
        if left.len() != right.len() {
            return Err(CombError::InvalidBufferLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> CombTelemetry {
        CombTelemetry {
            left_delay_samples: self.left.current_delay_samples(),
            right_delay_samples: self.right.current_delay_samples(),
            left_peak: self.left.last_peak(),
            right_peak: self.right.last_peak(),
            left_loop_peak: self.left.last_loop_peak(),
            right_loop_peak: self.right.last_loop_peak(),
            divergence_guard_trips: self
                .left
                .divergence_guard_trips()
                .saturating_add(self.right.divergence_guard_trips()),
        }
    }
}

pub fn midi_note_to_hz(note: f32, a4_hz: f32) -> Result<f32, CombError> {
    if !note.is_finite() || note < MIN_MIDI_NOTE || note > MAX_MIDI_NOTE {
        return Err(CombError::InvalidMidiNote);
    }
    if !a4_hz.is_finite() || a4_hz < MIN_A4_HZ || a4_hz > MAX_A4_HZ {
        return Err(CombError::InvalidReferencePitch);
    }
    Ok(a4_hz * exp2_f32((note - 69.0) / 12.0))
}

pub fn hz_to_delay_samples(freq_hz: f32, sample_rate_hz: f32) -> Result<f32, CombError> {
    validate_sample_rate(sample_rate_hz)?;
    let max_freq = sample_rate_hz / MIN_DELAY_SAMPLES;
    if !freq_hz.is_finite() || freq_hz < MIN_FREQUENCY_HZ || freq_hz > max_freq {
        return Err(CombError::InvalidFrequency);
    }
    let delay = sample_rate_hz / freq_hz;
    validate_delay_samples(delay)?;
    Ok(delay)
}

pub fn rt60_to_feedback_gain(
    rt60_seconds: f32,
    delay_samples: f32,
    sample_rate_hz: f32,
) -> Result<f32, CombError> {
    validate_sample_rate(sample_rate_hz)?;
    validate_delay_samples(delay_samples)?;
    if !rt60_seconds.is_finite() || rt60_seconds <= 0.0 {
        return Err(CombError::InvalidRt60);
    }
    let delay_sec = delay_samples / sample_rate_hz;
    let gain = exp_f32(-LN_1000_F32 * delay_sec / rt60_seconds);
    Ok(clamp_f32(gain, 0.0, MAX_FEEDBACK_ABS))
}

pub fn theoretical_harmonic_hz(
    fundamental_hz: f32,
    polarity: FeedbackPolarity,
    harmonic_index: usize,
) -> f32 {
    let k = harmonic_index as f32;
    match polarity {
        FeedbackPolarity::Positive => (k + 1.0) * fundamental_hz,
        FeedbackPolarity::Negative => (k + 0.5) * fundamental_hz,
    }
}

pub fn comb_magnitude_response(
    freq_hz: f32,
    sample_rate_hz: f32,
    delay_samples: f32,
    ff_gain: f32,
    fb_gain: f32,
    polarity: FeedbackPolarity,
    topology: CombTopology,
) -> f32 {
    let omega_d = TAU_F32 * freq_hz * delay_samples / sample_rate_hz;
    let c = cos_f32(omega_d);
    let s = sin_f32(omega_d);
    let signed_fb = polarity.sign() * fb_gain;

    match topology {
        CombTopology::Feedforward => {
            let re = 1.0 + ff_gain * c;
            let im = -ff_gain * s;
            sqrt_f32(re * re + im * im)
        }
        CombTopology::Feedback => {
            let re = 1.0 - signed_fb * c;
            let im = signed_fb * s;
            1.0 / sqrt_f32(max_f32(re * re + im * im, EPSILON_F32))
        }
        CombTopology::DualBidirectional => {
            let num_re = 1.0 + ff_gain * c;
            let num_im = -ff_gain * s;
            let den_re = 1.0 - signed_fb * c;
            let den_im = signed_fb * s;
            let num = sqrt_f32(num_re * num_re + num_im * num_im);
            let den = sqrt_f32(max_f32(den_re * den_re + den_im * den_im, EPSILON_F32));
            num / den
        }
    }
}

fn resolve_tuning_to_delay(tuning: TuningMode, sample_rate_hz: f32) -> Result<f32, CombError> {
    match tuning {
        TuningMode::FrequencyHz(hz) => hz_to_delay_samples(hz, sample_rate_hz),
        TuningMode::MidiNote { note, a4_hz } => {
            let hz = midi_note_to_hz(note, a4_hz)?;
            hz_to_delay_samples(hz, sample_rate_hz)
        }
        TuningMode::DelaySamples(samples) => {
            validate_delay_samples(samples)?;
            Ok(samples)
        }
    }
}

fn compute_stereo_delays(base_delay: f32, detune_cents: f32) -> (f32, f32) {
    if abs_f32(detune_cents) <= 1.0e-6 {
        return (base_delay, base_delay);
    }
    let ratio = exp2_f32(detune_cents / 2400.0);
    (base_delay * ratio, base_delay / ratio)
}

fn invert_polarity(polarity: FeedbackPolarity) -> FeedbackPolarity {
    match polarity {
        FeedbackPolarity::Positive => FeedbackPolarity::Negative,
        FeedbackPolarity::Negative => FeedbackPolarity::Positive,
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), CombError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(CombError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_delay_samples(delay_samples: f32) -> Result<(), CombError> {
    if !delay_samples.is_finite()
        || delay_samples < MIN_DELAY_SAMPLES
        || delay_samples > MAX_USABLE_DELAY_SAMPLES
    {
        return Err(CombError::InvalidDelaySamples);
    }
    Ok(())
}

fn smoothing_coeff(smoothing_ms: f32, sample_rate_hz: f32) -> f32 {
    if smoothing_ms <= 0.0 {
        return 0.0;
    }
    let tau_samples = (smoothing_ms * 0.001) * sample_rate_hz;
    clamp_f32(exp_f32(-1.0 / max_f32(tau_samples, 1.0)), 0.0, 0.99999)
}

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() {
        flush_denormal(x)
    } else {
        0.0
    }
}

fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_GUARD_F32 {
        0.0
    } else {
        x
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    min_f32(max_f32(x, lo), hi)
}

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if x < f { f - 1.0 } else { f }
}

fn exp2_f32(x: f32) -> f32 {
    if x <= -126.0 {
        return 0.0;
    }
    if x >= 127.0 {
        return f32::MAX;
    }
    let xi = floor_f32(x) as i32;
    let xf = x - (xi as f32);
    let poly = 1.0
        + xf * (0.693_147_2
            + xf * (0.240_226_5
                + xf * (0.055_504_11 + xf * (0.009_618_129 + xf * 0.001_333_355_8))));
    let pow2_int = f32::from_bits(((xi + 127) as u32) << 23);
    pow2_int * poly
}

fn exp_f32(x: f32) -> f32 {
    exp2_f32(x * LOG2_E_F32)
}

fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let half = 0.5 * x;
    let bits = x.to_bits();
    let mut y = f32::from_bits((bits >> 1) + 0x1fc0_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    let _ = half;
    y
}

fn sin_f32(x: f32) -> f32 {
    let mut r = x - floor_f32((x + PI_F32) / TAU_F32) * TAU_F32;
    if r > 0.5 * PI_F32 {
        r = PI_F32 - r;
    } else if r < -0.5 * PI_F32 {
        r = -PI_F32 - r;
    }
    let r2 = r * r;
    r * (1.0
        + r2 * (-1.666_666_7e-1 + r2 * (8.333_334e-3 + r2 * (-1.984_127e-4 + r2 * 2.755_732e-6))))
}

fn cos_f32(x: f32) -> f32 {
    sin_f32(x + 0.5 * PI_F32)
}

fn fast_tanh_f32(x: f32) -> f32 {
    if x >= 3.0 {
        return 1.0;
    }
    if x <= -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn cubic_soft_clip_f32(x: f32) -> f32 {
    if x >= 1.5 {
        return 1.0;
    }
    if x <= -1.5 {
        return -1.0;
    }
    x - (4.0 / 27.0) * x * x * x
}

pub fn max_delay_capacity_samples() -> usize {
    MAX_DELAY_LINE_LEN
}

pub fn natural_log_two() -> f32 {
    LN_2_F32
}

#[cfg(test)]
mod tests;
