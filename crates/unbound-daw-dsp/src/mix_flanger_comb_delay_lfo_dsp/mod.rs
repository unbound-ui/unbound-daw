#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f64::consts::PI;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 8192;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const INTERP_GUARD_SAMPLES: usize = 4;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_BASE_DELAY_MS: f64 = 0.1;
const MAX_BASE_DELAY_MS: f64 = 15.0;
const MAX_DEPTH_MS: f64 = 10.0;
const MIN_LFO_RATE_HZ: f64 = 0.01;
const MAX_LFO_RATE_HZ: f64 = 20.0;
const MAX_FEEDBACK_AMOUNT: f64 = 0.95;
const MIN_DAMPING_CUTOFF_HZ: f64 = 200.0;
const MAX_SMOOTHING_MS: f64 = 200.0;
const MAX_FEEDBACK_DRIVE: f64 = 4.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlangerError {
    InvalidSampleRate,
    InvalidBaseDelayMs,
    InvalidDepthMs,
    DelayRangeExceeded,
    InvalidLfoRateHz,
    InvalidFeedbackAmount,
    InvalidMix,
    InvalidStereoPhaseOffset,
    InvalidDampingCutoffHz,
    InvalidSmoothingMs,
    InvalidFeedbackDrive,
    NonFiniteInput,
    BufferLengthMismatch,
}

impl FlangerError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且位于 8000 至 384000 赫兹之间",
            Self::InvalidBaseDelayMs => "基础延时必须为有限数值且位于 0.1 至 15.0 毫秒之间",
            Self::InvalidDepthMs => "调制深度必须为有限数值且位于 0.0 至 10.0 毫秒之间",
            Self::DelayRangeExceeded => "基础延时与调制深度所需样本数超出环形缓冲区最大容量上限",
            Self::InvalidLfoRateHz => "低频振荡器频率必须为有限数值且位于 0.01 至 20.0 赫兹之间",
            Self::InvalidFeedbackAmount => "反馈强度必须为有限数值且位于 0.0 至 0.95 之间",
            Self::InvalidMix => "干湿混合比必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidStereoPhaseOffset => {
                "立体声相位偏移必须为有限数值且位于 0.0 至 1.0 周期之间"
            }
            Self::InvalidDampingCutoffHz => {
                "反馈阻尼截止频率必须为有限数值且位于 200 赫兹至奈奎斯特频率的 0.45 倍之间"
            }
            Self::InvalidSmoothingMs => "参数平滑时间必须为有限数值且位于 0.0 至 200.0 毫秒之间",
            Self::InvalidFeedbackDrive => "反馈饱和驱动量必须为有限数值且位于 0.0 至 4.0 之间",
            Self::NonFiniteInput => "输入音频采样包含非有限数值",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        }
    }
}

impl fmt::Display for FlangerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for FlangerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    Parabolic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackPolarity {
    Positive,
    Negative,
}

impl FeedbackPolarity {
    pub fn sign(self) -> f64 {
        match self {
            Self::Positive => 1.0,
            Self::Negative => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombTopology {
    Classic,
    ThroughZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    CubicHermite,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlangerConfig {
    pub sample_rate_hz: f64,
    pub base_delay_ms: f64,
    pub depth_ms: f64,
    pub lfo_rate_hz: f64,
    pub lfo_waveform: LfoWaveform,
    pub feedback_amount: f64,
    pub feedback_polarity: FeedbackPolarity,
    pub mix: f64,
    pub stereo_phase_offset_turns: f64,
    pub damping_cutoff_hz: f64,
    pub feedback_drive: f64,
    pub topology: CombTopology,
    pub interpolation: InterpolationMode,
    pub smoothing_ms: f64,
    pub dry_invert: bool,
    pub manual_mode: bool,
}

impl FlangerConfig {
    pub fn default_for_sample_rate(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            base_delay_ms: 1.5,
            depth_ms: 2.0,
            lfo_rate_hz: 0.35,
            lfo_waveform: LfoWaveform::Sine,
            feedback_amount: 0.55,
            feedback_polarity: FeedbackPolarity::Positive,
            mix: 0.5,
            stereo_phase_offset_turns: 0.25,
            damping_cutoff_hz: 8_000.0,
            feedback_drive: 0.5,
            topology: CombTopology::Classic,
            interpolation: InterpolationMode::CubicHermite,
            smoothing_ms: 8.0,
            dry_invert: false,
            manual_mode: false,
        }
    }

    pub fn signed_feedback(&self) -> f64 {
        self.feedback_amount * self.feedback_polarity.sign()
    }

    pub fn validate(&self) -> Result<(), FlangerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(FlangerError::InvalidSampleRate);
        }
        if !self.base_delay_ms.is_finite()
            || self.base_delay_ms < MIN_BASE_DELAY_MS
            || self.base_delay_ms > MAX_BASE_DELAY_MS
        {
            return Err(FlangerError::InvalidBaseDelayMs);
        }
        if !self.depth_ms.is_finite() || self.depth_ms < 0.0 || self.depth_ms > MAX_DEPTH_MS {
            return Err(FlangerError::InvalidDepthMs);
        }
        let max_delay_ms = match self.topology {
            CombTopology::Classic => self.base_delay_ms + self.depth_ms,
            CombTopology::ThroughZero => self.base_delay_ms + 2.0 * self.depth_ms,
        };
        let max_needed_samples = max_delay_ms * 0.001 * self.sample_rate_hz;
        let max_supported = (MAX_DELAY_SAMPLES - INTERP_GUARD_SAMPLES) as f64;
        if !max_needed_samples.is_finite() || max_needed_samples > max_supported {
            return Err(FlangerError::DelayRangeExceeded);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < MIN_LFO_RATE_HZ
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(FlangerError::InvalidLfoRateHz);
        }
        if !self.feedback_amount.is_finite()
            || self.feedback_amount < 0.0
            || self.feedback_amount > MAX_FEEDBACK_AMOUNT
        {
            return Err(FlangerError::InvalidFeedbackAmount);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(FlangerError::InvalidMix);
        }
        if !self.stereo_phase_offset_turns.is_finite()
            || self.stereo_phase_offset_turns < 0.0
            || self.stereo_phase_offset_turns > 1.0
        {
            return Err(FlangerError::InvalidStereoPhaseOffset);
        }
        let max_damping = self.sample_rate_hz * 0.45;
        if !self.damping_cutoff_hz.is_finite()
            || self.damping_cutoff_hz < MIN_DAMPING_CUTOFF_HZ
            || self.damping_cutoff_hz > max_damping
        {
            return Err(FlangerError::InvalidDampingCutoffHz);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(FlangerError::InvalidSmoothingMs);
        }
        if !self.feedback_drive.is_finite()
            || self.feedback_drive < 0.0
            || self.feedback_drive > MAX_FEEDBACK_DRIVE
        {
            return Err(FlangerError::InvalidFeedbackDrive);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlangerTelemetry {
    pub lfo_phase_left: f64,
    pub lfo_phase_right: f64,
    pub current_delay_ms_left: f64,
    pub current_delay_ms_right: f64,
    pub primary_notch_hz_left: f64,
    pub primary_peak_hz_left: f64,
    pub peak_output_abs: f64,
    pub feedback_energy_left: f64,
    pub feedback_energy_right: f64,
    pub samples_processed: u64,
}

#[derive(Clone)]
struct RingDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
}

impl RingDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    fn write(&mut self, sample: f64) {
        self.buffer[self.write_pos] = flush_denormal(sample) as f32;
        self.write_pos = (self.write_pos + 1) & DELAY_MASK;
    }

    fn read_int(&self, delay_samples: usize) -> f64 {
        let clamped = delay_samples.clamp(1, MAX_DELAY_SAMPLES - 1);
        let idx = self.write_pos.wrapping_sub(clamped) & DELAY_MASK;
        self.buffer[idx] as f64
    }

    fn read(&self, delay_samples: f64, mode: InterpolationMode) -> f64 {
        let max_d = (MAX_DELAY_SAMPLES - INTERP_GUARD_SAMPLES) as f64;
        let d = delay_samples.clamp(1.0, max_d);
        let idx = d as usize;
        let frac = d - (idx as f64);
        match mode {
            InterpolationMode::Linear => {
                let s0 = self.read_int(idx);
                let s1 = self.read_int(idx + 1);
                s0 + (s1 - s0) * frac
            }
            InterpolationMode::CubicHermite => {
                if idx < 2 {
                    let s0 = self.read_int(idx);
                    let s1 = self.read_int(idx + 1);
                    return s0 + (s1 - s0) * frac;
                }
                let xm1 = self.read_int(idx - 1);
                let x0 = self.read_int(idx);
                let x1 = self.read_int(idx + 1);
                let x2 = self.read_int(idx + 2);
                let c0 = x0;
                let c1 = 0.5 * (x1 - xm1);
                let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
                let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
                ((c3 * frac + c2) * frac + c1) * frac + c0
            }
        }
    }
}

#[derive(Clone, Copy)]
struct OnePoleLowpass {
    state: f64,
    coeff: f64,
}

impl OnePoleLowpass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            state: 0.0,
            coeff: one_pole_coeff(cutoff_hz, sample_rate_hz),
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.coeff = one_pole_coeff(cutoff_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = (1.0 - self.coeff) * input + self.coeff * self.state;
        self.state = flush_denormal(out);
        self.state
    }
}

#[derive(Clone, Copy)]
struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    fn new(initial: f64, smoothing_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: smoothing_coeff(smoothing_ms, sample_rate_hz),
        }
    }

    fn set_target(&mut self, target: f64, smoothing_ms: f64, sample_rate_hz: f64) {
        self.target = target;
        self.coeff = smoothing_coeff(smoothing_ms, sample_rate_hz);
        if self.coeff == 0.0 {
            self.current = target;
        }
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f64 {
        self.current = flush_denormal((1.0 - self.coeff) * self.target + self.coeff * self.current);
        self.current
    }
}

#[derive(Clone)]
struct FlangerChannel {
    wet_delay: RingDelayLine,
    dry_delay: RingDelayLine,
    damping: OnePoleLowpass,
    feedback_energy: f64,
    last_delay_ms: f64,
}

impl FlangerChannel {
    fn new(config: &FlangerConfig) -> Self {
        Self {
            wet_delay: RingDelayLine::new(),
            dry_delay: RingDelayLine::new(),
            damping: OnePoleLowpass::new(config.damping_cutoff_hz, config.sample_rate_hz),
            feedback_energy: 0.0,
            last_delay_ms: config.base_delay_ms,
        }
    }

    fn reset(&mut self, base_delay_ms: f64) {
        self.wet_delay.reset();
        self.dry_delay.reset();
        self.damping.reset();
        self.feedback_energy = 0.0;
        self.last_delay_ms = base_delay_ms;
    }

    #[allow(clippy::too_many_arguments)]
    fn process(
        &mut self,
        input: f64,
        base_delay_ms: f64,
        depth_ms: f64,
        lfo_bipolar: f64,
        signed_fb: f64,
        mix: f64,
        feedback_drive: f64,
        sample_rate_hz: f64,
        topology: CombTopology,
        interpolation: InterpolationMode,
        dry_invert: bool,
        manual_mode: bool,
    ) -> f64 {
        let mod_bipolar = if manual_mode { 0.0 } else { lfo_bipolar };
        let (wet_delay_ms, dry_sample) = match topology {
            CombTopology::Classic => {
                let unipolar = 0.5 * (mod_bipolar + 1.0);
                let delay_ms = base_delay_ms + depth_ms * unipolar;
                (delay_ms, input)
            }
            CombTopology::ThroughZero => {
                let center_ms = base_delay_ms + depth_ms;
                let center_samples = center_ms * 0.001 * sample_rate_hz;
                let dry_delayed = self.dry_delay.read(center_samples, interpolation);
                self.dry_delay.write(input);
                let delay_ms = center_ms + depth_ms * mod_bipolar;
                (delay_ms, dry_delayed)
            }
        };

        self.last_delay_ms = wet_delay_ms;
        let wet_delay_samples = wet_delay_ms * 0.001 * sample_rate_hz;
        let delayed = self.wet_delay.read(wet_delay_samples, interpolation);
        let damped = self.damping.process(delayed);
        let saturated = apply_feedback_saturation(damped, feedback_drive);
        let fb_signal = flush_denormal(signed_fb * saturated);
        self.feedback_energy =
            flush_denormal(0.995 * self.feedback_energy + 0.005 * (fb_signal * fb_signal));

        let line_in = (input + fb_signal).clamp(-8.0, 8.0);
        self.wet_delay.write(line_in);

        let dry_term = if dry_invert { -dry_sample } else { dry_sample };
        flush_denormal((1.0 - mix) * dry_term + mix * delayed)
    }
}

#[derive(Clone)]
pub struct FlangerDsp {
    config: FlangerConfig,
    left: FlangerChannel,
    right: FlangerChannel,
    lfo_phase: f64,
    base_delay_smoother: ParamSmoother,
    depth_smoother: ParamSmoother,
    feedback_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    peak_output_abs: f64,
    samples_processed: u64,
}

impl FlangerDsp {
    pub fn new(config: FlangerConfig) -> Result<Self, FlangerError> {
        config.validate()?;
        let signed_fb = config.signed_feedback();
        Ok(Self {
            left: FlangerChannel::new(&config),
            right: FlangerChannel::new(&config),
            lfo_phase: 0.0,
            base_delay_smoother: ParamSmoother::new(
                config.base_delay_ms,
                config.smoothing_ms,
                config.sample_rate_hz,
            ),
            depth_smoother: ParamSmoother::new(
                config.depth_ms,
                config.smoothing_ms,
                config.sample_rate_hz,
            ),
            feedback_smoother: ParamSmoother::new(
                signed_fb,
                config.smoothing_ms,
                config.sample_rate_hz,
            ),
            mix_smoother: ParamSmoother::new(
                config.mix,
                config.smoothing_ms,
                config.sample_rate_hz,
            ),
            peak_output_abs: 0.0,
            samples_processed: 0,
            config,
        })
    }

    pub fn config(&self) -> FlangerConfig {
        self.config
    }

    pub fn update_config(&mut self, config: FlangerConfig) -> Result<(), FlangerError> {
        config.validate()?;
        let signed_fb = config.signed_feedback();
        self.base_delay_smoother.set_target(
            config.base_delay_ms,
            config.smoothing_ms,
            config.sample_rate_hz,
        );
        self.depth_smoother
            .set_target(config.depth_ms, config.smoothing_ms, config.sample_rate_hz);
        self.feedback_smoother
            .set_target(signed_fb, config.smoothing_ms, config.sample_rate_hz);
        self.mix_smoother
            .set_target(config.mix, config.smoothing_ms, config.sample_rate_hz);
        self.left
            .damping
            .set_cutoff(config.damping_cutoff_hz, config.sample_rate_hz);
        self.right
            .damping
            .set_cutoff(config.damping_cutoff_hz, config.sample_rate_hz);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset(self.config.base_delay_ms);
        self.right.reset(self.config.base_delay_ms);
        self.lfo_phase = 0.0;
        self.base_delay_smoother.snap(self.config.base_delay_ms);
        self.depth_smoother.snap(self.config.depth_ms);
        self.feedback_smoother.snap(self.config.signed_feedback());
        self.mix_smoother.snap(self.config.mix);
        self.peak_output_abs = 0.0;
        self.samples_processed = 0;
    }

    pub fn set_lfo_phase(&mut self, phase_turns: f64) -> Result<(), FlangerError> {
        if !phase_turns.is_finite() {
            return Err(FlangerError::InvalidStereoPhaseOffset);
        }
        self.lfo_phase = wrap_phase(phase_turns);
        Ok(())
    }

    pub fn process_sample_mono(&mut self, input: f32) -> Result<f32, FlangerError> {
        if !input.is_finite() {
            return Err(FlangerError::NonFiniteInput);
        }
        let base_ms = self.base_delay_smoother.next();
        let depth_ms = self.depth_smoother.next();
        let signed_fb = self.feedback_smoother.next();
        let mix = self.mix_smoother.next();

        let lfo_l = evaluate_lfo(self.lfo_phase, self.config.lfo_waveform);
        let out_l = self.left.process(
            input as f64,
            base_ms,
            depth_ms,
            lfo_l,
            signed_fb,
            mix,
            self.config.feedback_drive,
            self.config.sample_rate_hz,
            self.config.topology,
            self.config.interpolation,
            self.config.dry_invert,
            self.config.manual_mode,
        );

        self.advance_lfo();
        let abs_l = out_l.abs();
        if abs_l > self.peak_output_abs {
            self.peak_output_abs = abs_l;
        }
        self.samples_processed = self.samples_processed.saturating_add(1);
        Ok(out_l as f32)
    }

    pub fn process_sample_stereo(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), FlangerError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(FlangerError::NonFiniteInput);
        }
        let base_ms = self.base_delay_smoother.next();
        let depth_ms = self.depth_smoother.next();
        let signed_fb = self.feedback_smoother.next();
        let mix = self.mix_smoother.next();

        let phase_l = self.lfo_phase;
        let phase_r = wrap_phase(phase_l + self.config.stereo_phase_offset_turns);
        let lfo_l = evaluate_lfo(phase_l, self.config.lfo_waveform);
        let lfo_r = evaluate_lfo(phase_r, self.config.lfo_waveform);

        let out_l = self.left.process(
            left as f64,
            base_ms,
            depth_ms,
            lfo_l,
            signed_fb,
            mix,
            self.config.feedback_drive,
            self.config.sample_rate_hz,
            self.config.topology,
            self.config.interpolation,
            self.config.dry_invert,
            self.config.manual_mode,
        );
        let out_r = self.right.process(
            right as f64,
            base_ms,
            depth_ms,
            lfo_r,
            signed_fb,
            mix,
            self.config.feedback_drive,
            self.config.sample_rate_hz,
            self.config.topology,
            self.config.interpolation,
            self.config.dry_invert,
            self.config.manual_mode,
        );

        self.advance_lfo();
        let max_abs = out_l.abs().max(out_r.abs());
        if max_abs > self.peak_output_abs {
            self.peak_output_abs = max_abs;
        }
        self.samples_processed = self.samples_processed.saturating_add(1);
        Ok((out_l as f32, out_r as f32))
    }

    pub fn process_block_mono(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), FlangerError> {
        if input.len() != output.len() {
            return Err(FlangerError::BufferLengthMismatch);
        }
        for (inp, out) in input.iter().zip(output.iter_mut()) {
            *out = self.process_sample_mono(*inp)?;
        }
        Ok(())
    }

    pub fn process_block_stereo(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), FlangerError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(FlangerError::BufferLengthMismatch);
        }
        let mut idx = 0_usize;
        while idx < len {
            let (l, r) = self.process_sample_stereo(in_left[idx], in_right[idx])?;
            out_left[idx] = l;
            out_right[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> FlangerTelemetry {
        let phase_l = self.lfo_phase;
        let phase_r = wrap_phase(phase_l + self.config.stereo_phase_offset_turns);
        let delay_l = self.left.last_delay_ms;
        let delay_r = self.right.last_delay_ms;
        let (primary_notch_hz_left, primary_peak_hz_left) =
            comb_primary_frequencies(delay_l, self.config.feedback_polarity);
        FlangerTelemetry {
            lfo_phase_left: phase_l,
            lfo_phase_right: phase_r,
            current_delay_ms_left: delay_l,
            current_delay_ms_right: delay_r,
            primary_notch_hz_left,
            primary_peak_hz_left,
            peak_output_abs: self.peak_output_abs,
            feedback_energy_left: self.left.feedback_energy,
            feedback_energy_right: self.right.feedback_energy,
            samples_processed: self.samples_processed,
        }
    }

    fn advance_lfo(&mut self) {
        if !self.config.manual_mode {
            let inc = self.config.lfo_rate_hz / self.config.sample_rate_hz;
            self.lfo_phase = wrap_phase(self.lfo_phase + inc);
        }
    }
}

pub fn comb_primary_frequencies(delay_ms: f64, polarity: FeedbackPolarity) -> (f64, f64) {
    if !delay_ms.is_finite() || delay_ms <= 0.0 {
        return (0.0, 0.0);
    }
    let fundamental = 1000.0 / delay_ms;
    match polarity {
        FeedbackPolarity::Positive => (0.5 * fundamental, fundamental),
        FeedbackPolarity::Negative => (fundamental, 0.5 * fundamental),
    }
}

pub fn comb_magnitude_response(
    delay_ms: f64,
    feedback_amount: f64,
    polarity: FeedbackPolarity,
    mix: f64,
    freq_hz: f64,
) -> Result<f64, FlangerError> {
    if !delay_ms.is_finite() || delay_ms < MIN_BASE_DELAY_MS || delay_ms > 35.0 {
        return Err(FlangerError::InvalidBaseDelayMs);
    }
    if !feedback_amount.is_finite()
        || feedback_amount < 0.0
        || feedback_amount > MAX_FEEDBACK_AMOUNT
    {
        return Err(FlangerError::InvalidFeedbackAmount);
    }
    if !mix.is_finite() || mix < 0.0 || mix > 1.0 {
        return Err(FlangerError::InvalidMix);
    }
    if !freq_hz.is_finite() || freq_hz < 0.0 {
        return Err(FlangerError::NonFiniteInput);
    }
    let turns = freq_hz * delay_ms * 0.001;
    let c = cos_turns(turns);
    let s = sin_turns(turns);
    let g = feedback_amount * polarity.sign();
    let denom = 1.0 - 2.0 * g * c + g * g;
    if denom <= 1.0e-18 {
        return Ok(0.0);
    }
    let h_fb_re = (c - g) / denom;
    let h_fb_im = -s / denom;
    let total_re = (1.0 - mix) + mix * h_fb_re;
    let total_im = mix * h_fb_im;
    Ok(sqrt_approx(total_re * total_re + total_im * total_im))
}

pub fn evaluate_lfo(phase_turns: f64, waveform: LfoWaveform) -> f64 {
    let p = wrap_phase(phase_turns);
    match waveform {
        LfoWaveform::Sine => sin_turns(p),
        LfoWaveform::Triangle => {
            if p < 0.25 {
                4.0 * p
            } else if p < 0.75 {
                2.0 - 4.0 * p
            } else {
                4.0 * p - 4.0
            }
        }
        LfoWaveform::Parabolic => {
            if p < 0.5 {
                let u = 4.0 * p - 1.0;
                1.0 - u * u
            } else {
                let u = 4.0 * (p - 0.5) - 1.0;
                -(1.0 - u * u)
            }
        }
    }
}

fn apply_feedback_saturation(sample: f64, drive: f64) -> f64 {
    if drive <= 0.0 {
        return sample.clamp(-1.0, 1.0);
    }
    let driven = sample * (1.0 + drive);
    soft_clip_tanh_approx(driven)
}

fn soft_clip_tanh_approx(x: f64) -> f64 {
    if x >= 3.0 {
        return 1.0;
    }
    if x <= -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn one_pole_coeff(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let omega = 2.0 * PI * cutoff_hz / sample_rate_hz;
    exp_neg_approx(omega).clamp(0.0, 0.9999)
}

fn smoothing_coeff(smoothing_ms: f64, sample_rate_hz: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 0.0;
    }
    let tau_samples = smoothing_ms * 0.001 * sample_rate_hz;
    if tau_samples <= 0.0 {
        return 0.0;
    }
    exp_neg_approx(1.0 / tau_samples).clamp(0.0, 0.99999)
}

fn exp_neg_approx(x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x >= 20.0 {
        return 0.0;
    }
    let half = 0.5 * x;
    let sq = x * x / 12.0;
    let num = 1.0 - half + sq;
    let den = 1.0 + half + sq;
    if num <= 0.0 {
        let mut t = x;
        let mut steps = 0_usize;
        while t > 1.0 && steps < 8 {
            t *= 0.5;
            steps += 1;
        }
        let h = 0.5 * t;
        let s = t * t / 12.0;
        let mut val = (1.0 - h + s) / (1.0 + h + s);
        let mut i = 0_usize;
        while i < steps {
            val *= val;
            i += 1;
        }
        val
    } else {
        num / den
    }
}

fn wrap_phase(phase: f64) -> f64 {
    let mut p = phase;
    if p >= 1.0 || p <= -1.0 {
        let whole = (p as i64) as f64;
        p -= whole;
    }
    if p < 0.0 {
        p += 1.0;
    }
    if p >= 1.0 {
        p = 0.0;
    }
    p
}

fn sin_turns(phase: f64) -> f64 {
    let p = wrap_phase(phase);
    let (quad_p, sign) = if p < 0.25 {
        (p, 1.0)
    } else if p < 0.5 {
        (0.5 - p, 1.0)
    } else if p < 0.75 {
        (p - 0.5, -1.0)
    } else {
        (1.0 - p, -1.0)
    };
    let x = quad_p * 2.0 * PI;
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    let x9 = x7 * x2;
    let x11 = x9 * x2;
    let val = x - x3 / 6.0 + x5 / 120.0 - x7 / 5040.0 + x9 / 362_880.0 - x11 / 39_916_800.0;
    sign * val
}

fn cos_turns(phase: f64) -> f64 {
    sin_turns(phase + 0.25)
}

fn sqrt_approx(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1);
    let mut y = f64::from_bits(guess_bits);
    let mut i = 0_usize;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn flush_denormal(x: f64) -> f64 {
    if x.abs() < DENORMAL_THRESHOLD { 0.0 } else { x }
}

#[cfg(test)]
mod tests;
