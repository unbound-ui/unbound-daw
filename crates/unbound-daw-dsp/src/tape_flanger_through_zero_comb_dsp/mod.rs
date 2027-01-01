#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt::{Display, Formatter, Result as FmtResult};

#[cfg(test)]
mod tests;

const MAX_DELAY_SAMPLES: usize = 4096;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_INTERP_DELAY_SAMPLES: f32 = 2.0;
const MAX_INTERP_DELAY_SAMPLES: f32 = (MAX_DELAY_SAMPLES - 4) as f32;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_FIXED_DELAY_MS: f32 = 0.5;
const MAX_FIXED_DELAY_MS: f32 = 10.0;
const MAX_SWEEP_DEPTH_MS: f32 = 10.0;
const MAX_MANUAL_OFFSET_MS: f32 = 10.0;
const MAX_LFO_RATE_HZ: f32 = 20.0;
const MAX_STEREO_PHASE_DEG: f32 = 180.0;
const MAX_FEEDBACK_SUM: f32 = 0.98;
const MIN_HP_HZ: f32 = 20.0;
const MAX_HP_HZ: f32 = 2_000.0;
const MIN_LP_HZ: f32 = 500.0;
const MAX_LP_HZ: f32 = 20_000.0;
const MAX_TAPE_DRIVE: f32 = 4.0;
const MAX_OUTPUT_GAIN: f32 = 2.0;
const DC_BLOCKER_CUTOFF_HZ: f32 = 15.0;
const SUBNORMAL_THRESHOLD: f32 = 1.0e-20;
const INITIAL_PRNG_STATE: u64 = 0x5EED_CAFE_1234_5678;
const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const FRAC_PI_2: f32 = core::f32::consts::FRAC_PI_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeFlangerError {
    InvalidSampleRate,
    InvalidFixedDelay,
    InvalidSweepDepth,
    InvalidManualOffset,
    InvalidLfoRate,
    InvalidStereoPhase,
    InvalidFeedback,
    InvalidCrossFeedback,
    InvalidCombinedFeedback,
    InvalidDampingRange,
    InvalidTapeDrive,
    InvalidMix,
    InvalidOutputGain,
    BufferLengthMismatch,
    InterleavedLengthOdd,
}

impl Display for TapeFlangerError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限数值且位于八千至十九万二千赫兹之间",
            Self::InvalidFixedDelay => {
                "参考磁带固定延迟无效，必须位于零点五至十毫秒之间且满足插值下限"
            }
            Self::InvalidSweepDepth => "扫频深度无效，必须位于零至十毫秒之间",
            Self::InvalidManualOffset => "手动偏移量无效，必须位于负十至正十毫秒之间",
            Self::InvalidLfoRate => "低频振荡器频率无效，必须位于零至二十赫兹之间",
            Self::InvalidStereoPhase => "立体声相位差无效，必须位于零度至一百八十度之间",
            Self::InvalidFeedback => "主反馈系数无效，必须位于零至零点九八之间",
            Self::InvalidCrossFeedback => "交叉反馈系数无效，必须位于负零点九八至正零点九八之间",
            Self::InvalidCombinedFeedback => "主反馈与交叉反馈绝对值之和超过零点九八稳定上限",
            Self::InvalidDampingRange => {
                "反馈阻尼滤波截止频率无效，高通须低于低通且低于奈奎斯特上限"
            }
            Self::InvalidTapeDrive => "磁带饱和驱动量无效，必须位于零至四之间",
            Self::InvalidMix => "干湿混合比例无效，必须位于零至一之间",
            Self::InvalidOutputGain => "输出增益无效，必须位于零至二之间",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
            Self::InterleavedLengthOdd => "交错立体声缓冲区长度必须为偶数",
        };
        f.write_str(message)
    }
}

impl Error for TapeFlangerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    CubicHermite,
    Lagrange4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    LogSine,
    RandomHold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThroughZeroPolarity {
    Positive,
    Negative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackPolarity {
    Positive,
    Negative,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeFlangerConfig {
    pub sample_rate_hz: f32,
    pub fixed_delay_ms: f32,
    pub sweep_depth_ms: f32,
    pub manual_offset_ms: f32,
    pub lfo_rate_hz: f32,
    pub lfo_waveform: LfoWaveform,
    pub stereo_phase_deg: f32,
    pub interpolation: InterpolationMode,
    pub through_zero_polarity: ThroughZeroPolarity,
    pub feedback_polarity: FeedbackPolarity,
    pub feedback_amount: f32,
    pub cross_feedback: f32,
    pub feedback_hp_hz: f32,
    pub feedback_lp_hz: f32,
    pub tape_drive: f32,
    pub dc_blocker_enabled: bool,
    pub mix: f32,
    pub output_gain: f32,
}

impl Default for TapeFlangerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            fixed_delay_ms: 4.0,
            sweep_depth_ms: 2.5,
            manual_offset_ms: 0.0,
            lfo_rate_hz: 0.35,
            lfo_waveform: LfoWaveform::Sine,
            stereo_phase_deg: 90.0,
            interpolation: InterpolationMode::Lagrange4,
            through_zero_polarity: ThroughZeroPolarity::Negative,
            feedback_polarity: FeedbackPolarity::Positive,
            feedback_amount: 0.45,
            cross_feedback: 0.15,
            feedback_hp_hz: 80.0,
            feedback_lp_hz: 8_000.0,
            tape_drive: 0.25,
            dc_blocker_enabled: true,
            mix: 0.5,
            output_gain: 1.0,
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
        if !self.fixed_delay_ms.is_finite()
            || self.fixed_delay_ms < MIN_FIXED_DELAY_MS
            || self.fixed_delay_ms > MAX_FIXED_DELAY_MS
        {
            return Err(TapeFlangerError::InvalidFixedDelay);
        }
        let fixed_samples = ms_to_samples(self.fixed_delay_ms, self.sample_rate_hz);
        if fixed_samples < MIN_INTERP_DELAY_SAMPLES || fixed_samples > MAX_INTERP_DELAY_SAMPLES {
            return Err(TapeFlangerError::InvalidFixedDelay);
        }
        if !self.sweep_depth_ms.is_finite()
            || self.sweep_depth_ms < 0.0
            || self.sweep_depth_ms > MAX_SWEEP_DEPTH_MS
        {
            return Err(TapeFlangerError::InvalidSweepDepth);
        }
        if !self.manual_offset_ms.is_finite()
            || abs_f32(self.manual_offset_ms) > MAX_MANUAL_OFFSET_MS
        {
            return Err(TapeFlangerError::InvalidManualOffset);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < 0.0
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(TapeFlangerError::InvalidLfoRate);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > MAX_STEREO_PHASE_DEG
        {
            return Err(TapeFlangerError::InvalidStereoPhase);
        }
        if !self.feedback_amount.is_finite()
            || self.feedback_amount < 0.0
            || self.feedback_amount > MAX_FEEDBACK_SUM
        {
            return Err(TapeFlangerError::InvalidFeedback);
        }
        if !self.cross_feedback.is_finite() || abs_f32(self.cross_feedback) > MAX_FEEDBACK_SUM {
            return Err(TapeFlangerError::InvalidCrossFeedback);
        }
        if self.feedback_amount + abs_f32(self.cross_feedback) > MAX_FEEDBACK_SUM {
            return Err(TapeFlangerError::InvalidCombinedFeedback);
        }
        let nyquist_guard = self.sample_rate_hz * 0.48;
        if !self.feedback_hp_hz.is_finite()
            || !self.feedback_lp_hz.is_finite()
            || self.feedback_hp_hz < MIN_HP_HZ
            || self.feedback_hp_hz > MAX_HP_HZ
            || self.feedback_lp_hz < MIN_LP_HZ
            || self.feedback_lp_hz > MAX_LP_HZ
            || self.feedback_hp_hz >= self.feedback_lp_hz
            || self.feedback_lp_hz > nyquist_guard
        {
            return Err(TapeFlangerError::InvalidDampingRange);
        }
        if !self.tape_drive.is_finite() || self.tape_drive < 0.0 || self.tape_drive > MAX_TAPE_DRIVE
        {
            return Err(TapeFlangerError::InvalidTapeDrive);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TapeFlangerError::InvalidMix);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < 0.0
            || self.output_gain > MAX_OUTPUT_GAIN
        {
            return Err(TapeFlangerError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeFlangerTelemetry {
    pub fixed_delay_samples: f32,
    pub swept_delay_samples_left: f32,
    pub swept_delay_samples_right: f32,
    pub zero_crossing_delta_left_ms: f32,
    pub zero_crossing_delta_right_ms: f32,
    pub lfo_left: f32,
    pub lfo_right: f32,
    pub through_zero_events_left: u64,
    pub through_zero_events_right: u64,
}

#[derive(Debug, Clone)]
struct FractionalDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_index: usize,
}

impl FractionalDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_index: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_index = 0;
    }

    fn push(&mut self, sample: f32) {
        self.buffer[self.write_index] = sanitize_sample(sample);
        self.write_index = (self.write_index + 1) & DELAY_MASK;
    }

    fn sample_at_offset(&self, delay_int: usize) -> f32 {
        let idx = self.write_index.wrapping_sub(delay_int + 1) & DELAY_MASK;
        self.buffer[idx]
    }

    fn read(&self, delay_samples: f32, mode: InterpolationMode) -> f32 {
        let clamped = delay_samples.clamp(MIN_INTERP_DELAY_SAMPLES, MAX_INTERP_DELAY_SAMPLES);
        let base = floor_f32(clamped);
        let frac = clamped - base;
        let idx0 = base as usize;
        match mode {
            InterpolationMode::Linear => {
                let y0 = self.sample_at_offset(idx0);
                let y1 = self.sample_at_offset(idx0 + 1);
                sanitize_sample(y0 + frac * (y1 - y0))
            }
            InterpolationMode::CubicHermite => {
                let ym1 = self.sample_at_offset(idx0 - 1);
                let y0 = self.sample_at_offset(idx0);
                let y1 = self.sample_at_offset(idx0 + 1);
                let y2 = self.sample_at_offset(idx0 + 2);
                let c0 = y0;
                let c1 = 0.5 * (y1 - ym1);
                let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
                let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
                sanitize_sample(((c3 * frac + c2) * frac + c1) * frac + c0)
            }
            InterpolationMode::Lagrange4 => {
                let ym1 = self.sample_at_offset(idx0 - 1);
                let y0 = self.sample_at_offset(idx0);
                let y1 = self.sample_at_offset(idx0 + 1);
                let y2 = self.sample_at_offset(idx0 + 2);
                let d_m1 = frac + 1.0;
                let d_0 = frac;
                let d_1 = frac - 1.0;
                let d_2 = frac - 2.0;
                let w_m1 = -(d_0 * d_1 * d_2) * (1.0 / 6.0);
                let w_0 = (d_m1 * d_1 * d_2) * 0.5;
                let w_1 = -(d_m1 * d_0 * d_2) * 0.5;
                let w_2 = (d_m1 * d_0 * d_1) * (1.0 / 6.0);
                sanitize_sample(ym1 * w_m1 + y0 * w_0 + y1 * w_1 + y2 * w_2)
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpass {
    coeff: f32,
    state: f32,
}

impl OnePoleLowpass {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        Self {
            coeff: one_pole_coeff(cutoff_hz, sample_rate_hz),
            state: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        self.coeff = one_pole_coeff(cutoff_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        self.state = sanitize_sample(self.state + (1.0 - self.coeff) * (x - self.state));
        self.state
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHighpass {
    coeff: f32,
    prev_in: f32,
    prev_out: f32,
}

impl OnePoleHighpass {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        Self {
            coeff: one_pole_coeff(cutoff_hz, sample_rate_hz),
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        self.coeff = one_pole_coeff(cutoff_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        let y = sanitize_sample(self.coeff * (self.prev_out + x - self.prev_in));
        self.prev_in = x;
        self.prev_out = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct StereoLfo {
    phase_left: f32,
    prng_state: u64,
    hold_left: f32,
    hold_right: f32,
    last_right_wrapped: bool,
}

impl StereoLfo {
    fn new() -> Self {
        let mut lfo = Self {
            phase_left: 0.0,
            prng_state: INITIAL_PRNG_STATE,
            hold_left: 0.0,
            hold_right: 0.0,
            last_right_wrapped: false,
        };
        lfo.hold_left = lfo.next_random_bipolar();
        lfo.hold_right = lfo.next_random_bipolar();
        lfo
    }

    fn reset(&mut self) {
        self.phase_left = 0.0;
        self.prng_state = INITIAL_PRNG_STATE;
        self.last_right_wrapped = false;
        self.hold_left = self.next_random_bipolar();
        self.hold_right = self.next_random_bipolar();
    }

    fn next_random_bipolar(&mut self) -> f32 {
        let mut x = self.prng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.prng_state = x;
        let unit = ((x >> 40) as u32) as f32 * (1.0 / 16_777_216.0);
        (unit * 2.0 - 1.0).clamp(-1.0, 1.0)
    }

    fn sample_and_advance(
        &mut self,
        waveform: LfoWaveform,
        rate_hz: f32,
        sample_rate_hz: f32,
        stereo_phase_deg: f32,
    ) -> (f32, f32) {
        let phase_offset = stereo_phase_deg / 360.0;
        let mut phase_right = self.phase_left + phase_offset;
        if phase_right >= 1.0 {
            phase_right -= 1.0;
        }
        let out = match waveform {
            LfoWaveform::Sine => (sin_turns(self.phase_left), sin_turns(phase_right)),
            LfoWaveform::Triangle => (triangle_turns(self.phase_left), triangle_turns(phase_right)),
            LfoWaveform::LogSine => (log_sine_turns(self.phase_left), log_sine_turns(phase_right)),
            LfoWaveform::RandomHold => (self.hold_left, self.hold_right),
        };
        let phase_inc = rate_hz / sample_rate_hz;
        let next_left = self.phase_left + phase_inc;
        if next_left >= 1.0 {
            self.phase_left = next_left - floor_f32(next_left);
            self.hold_left = self.next_random_bipolar();
        } else {
            self.phase_left = next_left;
        }
        let next_right_raw = self.phase_left + phase_offset;
        let right_wrapped = next_right_raw >= 1.0;
        if right_wrapped && !self.last_right_wrapped {
            self.hold_right = self.next_random_bipolar();
        } else if stereo_phase_deg == 0.0 && next_left >= 1.0 {
            self.hold_right = self.hold_left;
        }
        self.last_right_wrapped = right_wrapped;
        out
    }
}

#[derive(Debug, Clone)]
pub struct ThroughZeroTapeFlanger {
    config: TapeFlangerConfig,
    fixed_deck_left: FractionalDelayLine,
    fixed_deck_right: FractionalDelayLine,
    swept_deck_left: FractionalDelayLine,
    swept_deck_right: FractionalDelayLine,
    fb_hp_left: OnePoleHighpass,
    fb_hp_right: OnePoleHighpass,
    fb_lp_left: OnePoleLowpass,
    fb_lp_right: OnePoleLowpass,
    dc_blocker_left: OnePoleHighpass,
    dc_blocker_right: OnePoleHighpass,
    lfo: StereoLfo,
    prev_fb_left: f32,
    prev_fb_right: f32,
    prev_delta_left_ms: f32,
    prev_delta_right_ms: f32,
    has_prev_delta: bool,
    telemetry: TapeFlangerTelemetry,
}

impl ThroughZeroTapeFlanger {
    pub fn new(config: TapeFlangerConfig) -> Result<Self, TapeFlangerError> {
        config.validate()?;
        let fixed_samples = ms_to_samples(config.fixed_delay_ms, config.sample_rate_hz);
        Ok(Self {
            fixed_deck_left: FractionalDelayLine::new(),
            fixed_deck_right: FractionalDelayLine::new(),
            swept_deck_left: FractionalDelayLine::new(),
            swept_deck_right: FractionalDelayLine::new(),
            fb_hp_left: OnePoleHighpass::new(config.feedback_hp_hz, config.sample_rate_hz),
            fb_hp_right: OnePoleHighpass::new(config.feedback_hp_hz, config.sample_rate_hz),
            fb_lp_left: OnePoleLowpass::new(config.feedback_lp_hz, config.sample_rate_hz),
            fb_lp_right: OnePoleLowpass::new(config.feedback_lp_hz, config.sample_rate_hz),
            dc_blocker_left: OnePoleHighpass::new(DC_BLOCKER_CUTOFF_HZ, config.sample_rate_hz),
            dc_blocker_right: OnePoleHighpass::new(DC_BLOCKER_CUTOFF_HZ, config.sample_rate_hz),
            lfo: StereoLfo::new(),
            prev_fb_left: 0.0,
            prev_fb_right: 0.0,
            prev_delta_left_ms: 0.0,
            prev_delta_right_ms: 0.0,
            has_prev_delta: false,
            telemetry: TapeFlangerTelemetry {
                fixed_delay_samples: fixed_samples,
                swept_delay_samples_left: fixed_samples,
                swept_delay_samples_right: fixed_samples,
                zero_crossing_delta_left_ms: 0.0,
                zero_crossing_delta_right_ms: 0.0,
                lfo_left: 0.0,
                lfo_right: 0.0,
                through_zero_events_left: 0,
                through_zero_events_right: 0,
            },
            config,
        })
    }

    pub fn config(&self) -> TapeFlangerConfig {
        self.config
    }

    pub fn set_config(&mut self, config: TapeFlangerConfig) -> Result<(), TapeFlangerError> {
        config.validate()?;
        self.config = config;
        self.fb_hp_left
            .set_cutoff(config.feedback_hp_hz, config.sample_rate_hz);
        self.fb_hp_right
            .set_cutoff(config.feedback_hp_hz, config.sample_rate_hz);
        self.fb_lp_left
            .set_cutoff(config.feedback_lp_hz, config.sample_rate_hz);
        self.fb_lp_right
            .set_cutoff(config.feedback_lp_hz, config.sample_rate_hz);
        self.dc_blocker_left
            .set_cutoff(DC_BLOCKER_CUTOFF_HZ, config.sample_rate_hz);
        self.dc_blocker_right
            .set_cutoff(DC_BLOCKER_CUTOFF_HZ, config.sample_rate_hz);
        self.telemetry.fixed_delay_samples =
            ms_to_samples(config.fixed_delay_ms, config.sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.fixed_deck_left.reset();
        self.fixed_deck_right.reset();
        self.swept_deck_left.reset();
        self.swept_deck_right.reset();
        self.fb_hp_left.reset();
        self.fb_hp_right.reset();
        self.fb_lp_left.reset();
        self.fb_lp_right.reset();
        self.dc_blocker_left.reset();
        self.dc_blocker_right.reset();
        self.lfo.reset();
        self.prev_fb_left = 0.0;
        self.prev_fb_right = 0.0;
        self.prev_delta_left_ms = 0.0;
        self.prev_delta_right_ms = 0.0;
        self.has_prev_delta = false;
        let fixed_samples = ms_to_samples(self.config.fixed_delay_ms, self.config.sample_rate_hz);
        self.telemetry = TapeFlangerTelemetry {
            fixed_delay_samples: fixed_samples,
            swept_delay_samples_left: fixed_samples,
            swept_delay_samples_right: fixed_samples,
            zero_crossing_delta_left_ms: 0.0,
            zero_crossing_delta_right_ms: 0.0,
            lfo_left: 0.0,
            lfo_right: 0.0,
            through_zero_events_left: 0,
            through_zero_events_right: 0,
        };
    }

    pub fn telemetry(&self) -> TapeFlangerTelemetry {
        self.telemetry
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        let (out_l, _) = self.process_stereo_sample(input, input);
        out_l
    }

    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);

        let (lfo_l, lfo_r) = self.lfo.sample_and_advance(
            self.config.lfo_waveform,
            self.config.lfo_rate_hz,
            self.config.sample_rate_hz,
            self.config.stereo_phase_deg,
        );

        let fixed_samples = ms_to_samples(self.config.fixed_delay_ms, self.config.sample_rate_hz)
            .clamp(MIN_INTERP_DELAY_SAMPLES, MAX_INTERP_DELAY_SAMPLES);
        let raw_delta_l_ms = self.config.manual_offset_ms + lfo_l * self.config.sweep_depth_ms;
        let raw_delta_r_ms = self.config.manual_offset_ms + lfo_r * self.config.sweep_depth_ms;

        let swept_samples_l = (fixed_samples
            + ms_to_samples(raw_delta_l_ms, self.config.sample_rate_hz))
        .clamp(MIN_INTERP_DELAY_SAMPLES, MAX_INTERP_DELAY_SAMPLES);
        let swept_samples_r = (fixed_samples
            + ms_to_samples(raw_delta_r_ms, self.config.sample_rate_hz))
        .clamp(MIN_INTERP_DELAY_SAMPLES, MAX_INTERP_DELAY_SAMPLES);

        let actual_delta_l_ms =
            samples_to_ms(swept_samples_l - fixed_samples, self.config.sample_rate_hz);
        let actual_delta_r_ms =
            samples_to_ms(swept_samples_r - fixed_samples, self.config.sample_rate_hz);

        if self.has_prev_delta {
            if crossed_zero(self.prev_delta_left_ms, actual_delta_l_ms) {
                self.telemetry.through_zero_events_left =
                    self.telemetry.through_zero_events_left.saturating_add(1);
            }
            if crossed_zero(self.prev_delta_right_ms, actual_delta_r_ms) {
                self.telemetry.through_zero_events_right =
                    self.telemetry.through_zero_events_right.saturating_add(1);
            }
        }
        self.prev_delta_left_ms = actual_delta_l_ms;
        self.prev_delta_right_ms = actual_delta_r_ms;
        self.has_prev_delta = true;

        let fb_sign = match self.config.feedback_polarity {
            FeedbackPolarity::Positive => 1.0,
            FeedbackPolarity::Negative => -1.0,
        };
        let fb_main = fb_sign * self.config.feedback_amount;
        let fb_cross = self.config.cross_feedback;

        let fb_in_l = sanitize_sample(self.prev_fb_left * fb_main + self.prev_fb_right * fb_cross);
        let fb_in_r = sanitize_sample(self.prev_fb_right * fb_main + self.prev_fb_left * fb_cross);

        let fb_damped_l = if fb_in_l == 0.0 {
            self.fb_lp_left.process(self.fb_hp_left.process(0.0))
        } else {
            self.fb_lp_left.process(self.fb_hp_left.process(fb_in_l))
        };
        let fb_damped_r = if fb_in_r == 0.0 {
            self.fb_lp_right.process(self.fb_hp_right.process(0.0))
        } else {
            self.fb_lp_right.process(self.fb_hp_right.process(fb_in_r))
        };

        let swept_write_l = tape_saturate(in_l + fb_damped_l, self.config.tape_drive);
        let swept_write_r = tape_saturate(in_r + fb_damped_r, self.config.tape_drive);

        self.fixed_deck_left.push(in_l);
        self.fixed_deck_right.push(in_r);
        self.swept_deck_left.push(swept_write_l);
        self.swept_deck_right.push(swept_write_r);

        let fixed_out_l = self
            .fixed_deck_left
            .read(fixed_samples, self.config.interpolation);
        let fixed_out_r = self
            .fixed_deck_right
            .read(fixed_samples, self.config.interpolation);
        let swept_out_l = self
            .swept_deck_left
            .read(swept_samples_l, self.config.interpolation);
        let swept_out_r = self
            .swept_deck_right
            .read(swept_samples_r, self.config.interpolation);

        let swept_polarity = match self.config.through_zero_polarity {
            ThroughZeroPolarity::Positive => 1.0,
            ThroughZeroPolarity::Negative => -1.0,
        };

        let comb_l = sanitize_sample(0.5 * (fixed_out_l + swept_polarity * swept_out_l));
        let comb_r = sanitize_sample(0.5 * (fixed_out_r + swept_polarity * swept_out_r));

        self.prev_fb_left = tape_saturate(swept_out_l, self.config.tape_drive);
        self.prev_fb_right = tape_saturate(swept_out_r, self.config.tape_drive);

        let wet_l = if self.config.dc_blocker_enabled {
            self.dc_blocker_left.process(comb_l)
        } else {
            comb_l
        };
        let wet_r = if self.config.dc_blocker_enabled {
            self.dc_blocker_right.process(comb_r)
        } else {
            comb_r
        };

        let dry_weight = 1.0 - self.config.mix;
        let wet_weight = self.config.mix;
        let out_l = sanitize_sample(
            (fixed_out_l * dry_weight + wet_l * wet_weight) * self.config.output_gain,
        );
        let out_r = sanitize_sample(
            (fixed_out_r * dry_weight + wet_r * wet_weight) * self.config.output_gain,
        );

        self.telemetry.fixed_delay_samples = fixed_samples;
        self.telemetry.swept_delay_samples_left = swept_samples_l;
        self.telemetry.swept_delay_samples_right = swept_samples_r;
        self.telemetry.zero_crossing_delta_left_ms = actual_delta_l_ms;
        self.telemetry.zero_crossing_delta_right_ms = actual_delta_r_ms;
        self.telemetry.lfo_left = lfo_l;
        self.telemetry.lfo_right = lfo_r;

        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TapeFlangerError> {
        if left.len() != right.len() {
            return Err(TapeFlangerError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_stereo_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), TapeFlangerError> {
        if buffer.len() & 1 != 0 {
            return Err(TapeFlangerError::InterleavedLengthOdd);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (out_l, out_r) = self.process_stereo_sample(buffer[idx], buffer[idx + 1]);
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }
}

fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if abs_f32(x) < SUBNORMAL_THRESHOLD {
        return 0.0;
    }
    x
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

fn floor_f32(x: f32) -> f32 {
    let truncated = x as i64;
    let as_float = truncated as f32;
    if x < as_float {
        as_float - 1.0
    } else {
        as_float
    }
}

fn ms_to_samples(ms: f32, sample_rate_hz: f32) -> f32 {
    ms * 0.001 * sample_rate_hz
}

fn samples_to_ms(samples: f32, sample_rate_hz: f32) -> f32 {
    samples * 1_000.0 / sample_rate_hz
}

fn crossed_zero(prev: f32, curr: f32) -> bool {
    (prev < 0.0 && curr >= 0.0) || (prev > 0.0 && curr <= 0.0)
}

fn one_pole_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let exponent = -TAU * cutoff_hz / sample_rate_hz;
    exp_non_positive(exponent).clamp(0.0, 0.999_999)
}

fn exp_non_positive(x: f32) -> f32 {
    if x <= -20.0 {
        return 0.0;
    }
    if x >= 0.0 {
        return 1.0;
    }
    let scaled = x * 0.0625;
    let s2 = scaled * scaled;
    let s3 = s2 * scaled;
    let s4 = s2 * s2;
    let s5 = s4 * scaled;
    let mut y = 1.0 + scaled + s2 * 0.5 + s3 * (1.0 / 6.0) + s4 * (1.0 / 24.0) + s5 * (1.0 / 120.0);
    y *= y;
    y *= y;
    y *= y;
    y *= y;
    y
}

fn sin_turns(phase: f32) -> f32 {
    let wrapped = phase - floor_f32(phase);
    let mut angle = wrapped * TAU;
    if angle > PI {
        angle -= TAU;
    }
    if angle > FRAC_PI_2 {
        angle = PI - angle;
    } else if angle < -FRAC_PI_2 {
        angle = -PI - angle;
    }
    let x2 = angle * angle;
    let poly = 1.0
        + x2 * (-1.0 / 6.0 + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5_040.0 + x2 * (1.0 / 362_880.0))));
    (angle * poly).clamp(-1.0, 1.0)
}

fn triangle_turns(phase: f32) -> f32 {
    let wrapped = phase - floor_f32(phase);
    if wrapped < 0.25 {
        4.0 * wrapped
    } else if wrapped < 0.75 {
        2.0 - 4.0 * wrapped
    } else {
        4.0 * wrapped - 4.0
    }
}

fn log_sine_turns(phase: f32) -> f32 {
    let unit = 0.5 * (1.0 + sin_turns(phase));
    let min_exp = exp_non_positive(-2.0);
    let shaped = (exp_non_positive(2.0 * (unit - 1.0)) - min_exp) / (1.0 - min_exp);
    (shaped * 2.0 - 1.0).clamp(-1.0, 1.0)
}

fn soft_tanh(x: f32) -> f32 {
    if x >= 3.0 {
        return 1.0;
    }
    if x <= -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn tape_saturate(x: f32, drive: f32) -> f32 {
    let clean = sanitize_sample(x);
    if drive <= 0.0 {
        return clean;
    }
    let gain = 1.0 + drive;
    sanitize_sample(soft_tanh(clean * gain) / gain)
}
