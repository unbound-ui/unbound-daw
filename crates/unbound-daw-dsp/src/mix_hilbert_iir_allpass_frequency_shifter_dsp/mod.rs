#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, LN_2, LN_10, PI, TAU};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_STEREO_OFFSET_HZ: f64 = 2_000.0;
const MAX_FEEDBACK_ABS: f64 = 0.99;
const MAX_SMOOTHING_MS: f64 = 5_000.0;
const MAX_OUTPUT_GAIN: f64 = 4.0;
const FEEDBACK_BUFFER_LEN: usize = 4_096;
const DC_BLOCK_CUTOFF_HZ: f64 = 5.0;
const SQRT_2: f64 = 1.414_213_562_373_095_1;

const NIEMITALO_BRANCH_A_COEFFS: [f64; 4] = [
    0.692_387_8 * 0.692_387_8,
    0.936_065_432_295_9 * 0.936_065_432_295_9,
    0.988_229_522_686_0 * 0.988_229_522_686_0,
    0.998_748_845_273_7 * 0.998_748_845_273_7,
];

const NIEMITALO_BRANCH_B_COEFFS: [f64; 4] = [
    0.402_192_116_242_6 * 0.402_192_116_242_6,
    0.856_171_088_242_0 * 0.856_171_088_242_0,
    0.972_290_954_565_1 * 0.972_290_954_565_1,
    0.995_288_479_127_8 * 0.995_288_479_127_8,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HilbertShifterError {
    InvalidSampleRate,
    InvalidShiftHz,
    InvalidStereoOffsetHz,
    InvalidFeedback,
    InvalidFeedbackDelay,
    InvalidMix,
    InvalidOutputGain,
    InvalidSmoothingMs,
    InvalidSidebandBlend,
    InvalidBlockLength,
}

impl HilbertShifterError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为 8000 Hz 至 384000 Hz 之间的有限数值",
            Self::InvalidShiftHz => "频移量必须为有限数值且绝对值不超过奈奎斯特频率",
            Self::InvalidStereoOffsetHz => "立体声频移偏置必须为有限数值且绝对值不超过 2000 Hz",
            Self::InvalidFeedback => "反馈系数必须为有限数值且绝对值小于 0.99",
            Self::InvalidFeedbackDelay => "反馈延迟采样数必须位于 1 至 4096 之间",
            Self::InvalidMix => "干湿比必须为 0.0 至 1.0 之间的有限数值",
            Self::InvalidOutputGain => "输出增益必须为 0.0 至 4.0 之间的有限数值",
            Self::InvalidSmoothingMs => "参数平滑时间必须为 0.0 至 5000.0 ms 之间的有限数值",
            Self::InvalidSidebandBlend => "边带混合比必须为 0.0 至 1.0 之间的有限数值",
            Self::InvalidBlockLength => "立体声缓冲区长度不一致",
        }
    }
}

impl fmt::Display for HilbertShifterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebandMode {
    Upper,
    Lower,
    DualBlend,
    RingMod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackRouting {
    Disabled,
    SelfFeedback,
    CrossFeedback,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HilbertShifterConfig {
    pub sample_rate: f64,
    pub shift_hz: f64,
    pub stereo_offset_hz: f64,
    pub sideband_mode: SidebandMode,
    pub sideband_blend: f64,
    pub feedback: f64,
    pub feedback_delay_samples: usize,
    pub feedback_routing: FeedbackRouting,
    pub mix: f64,
    pub output_gain: f64,
    pub smoothing_ms: f64,
    pub enable_dc_blocker: bool,
    pub soft_clip_feedback: bool,
}

impl Default for HilbertShifterConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            shift_hz: 0.0,
            stereo_offset_hz: 0.0,
            sideband_mode: SidebandMode::Upper,
            sideband_blend: 1.0,
            feedback: 0.0,
            feedback_delay_samples: 512,
            feedback_routing: FeedbackRouting::SelfFeedback,
            mix: 1.0,
            output_gain: 1.0,
            smoothing_ms: 10.0,
            enable_dc_blocker: true,
            soft_clip_feedback: true,
        }
    }
}

impl HilbertShifterConfig {
    pub fn validate(&self) -> Result<(), HilbertShifterError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE_HZ
            || self.sample_rate > MAX_SAMPLE_RATE_HZ
        {
            return Err(HilbertShifterError::InvalidSampleRate);
        }
        let nyquist = 0.5 * self.sample_rate;
        if !self.shift_hz.is_finite() || fabs_f64(self.shift_hz) > nyquist {
            return Err(HilbertShifterError::InvalidShiftHz);
        }
        if !self.stereo_offset_hz.is_finite()
            || fabs_f64(self.stereo_offset_hz) > MAX_STEREO_OFFSET_HZ
        {
            return Err(HilbertShifterError::InvalidStereoOffsetHz);
        }
        if !self.feedback.is_finite() || fabs_f64(self.feedback) >= MAX_FEEDBACK_ABS {
            return Err(HilbertShifterError::InvalidFeedback);
        }
        if self.feedback_delay_samples == 0 || self.feedback_delay_samples > FEEDBACK_BUFFER_LEN {
            return Err(HilbertShifterError::InvalidFeedbackDelay);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(HilbertShifterError::InvalidMix);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < 0.0
            || self.output_gain > MAX_OUTPUT_GAIN
        {
            return Err(HilbertShifterError::InvalidOutputGain);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(HilbertShifterError::InvalidSmoothingMs);
        }
        if !self.sideband_blend.is_finite()
            || self.sideband_blend < 0.0
            || self.sideband_blend > 1.0
        {
            return Err(HilbertShifterError::InvalidSidebandBlend);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HilbertShifterTelemetry {
    pub current_shift_hz_left: f64,
    pub current_shift_hz_right: f64,
    pub current_mix: f64,
    pub current_feedback: f64,
    pub current_output_gain: f64,
    pub last_i_left: f64,
    pub last_q_left: f64,
    pub last_envelope_left: f64,
    pub last_i_right: f64,
    pub last_q_right: f64,
    pub last_envelope_right: f64,
    pub processed_frames: u64,
    pub sanitized_non_finite_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnalyticSample {
    pub in_phase: f64,
    pub quadrature: f64,
}

impl AnalyticSample {
    pub fn envelope(&self) -> f64 {
        sqrt_f64(self.in_phase * self.in_phase + self.quadrature * self.quadrature)
    }

    pub fn phase_radians(&self) -> f64 {
        atan2_f64(self.quadrature, self.in_phase)
    }
}

#[derive(Debug, Clone, Copy)]
struct AllpassZ2Section {
    coeff: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl AllpassZ2Section {
    fn new(coeff: f64) -> Self {
        Self {
            coeff,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let output = self.coeff * (input + self.y2) - self.x2;
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = output;
        output
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HilbertAllpassNetwork {
    branch_a: [AllpassZ2Section; 4],
    branch_b: [AllpassZ2Section; 4],
    delay_a: f64,
}

impl Default for HilbertAllpassNetwork {
    fn default() -> Self {
        Self::new()
    }
}

impl HilbertAllpassNetwork {
    pub fn new() -> Self {
        Self {
            branch_a: [
                AllpassZ2Section::new(NIEMITALO_BRANCH_A_COEFFS[0]),
                AllpassZ2Section::new(NIEMITALO_BRANCH_A_COEFFS[1]),
                AllpassZ2Section::new(NIEMITALO_BRANCH_A_COEFFS[2]),
                AllpassZ2Section::new(NIEMITALO_BRANCH_A_COEFFS[3]),
            ],
            branch_b: [
                AllpassZ2Section::new(NIEMITALO_BRANCH_B_COEFFS[0]),
                AllpassZ2Section::new(NIEMITALO_BRANCH_B_COEFFS[1]),
                AllpassZ2Section::new(NIEMITALO_BRANCH_B_COEFFS[2]),
                AllpassZ2Section::new(NIEMITALO_BRANCH_B_COEFFS[3]),
            ],
            delay_a: 0.0,
        }
    }

    pub fn reset(&mut self) {
        for section in &mut self.branch_a {
            section.reset();
        }
        for section in &mut self.branch_b {
            section.reset();
        }
        self.delay_a = 0.0;
    }

    pub fn process(&mut self, input: f64) -> AnalyticSample {
        let mut a = input;
        for section in &mut self.branch_a {
            a = section.process(a);
        }
        let q = self.delay_a;
        self.delay_a = a;

        let mut b = input;
        for section in &mut self.branch_b {
            b = section.process(b);
        }

        AnalyticSample {
            in_phase: b,
            quadrature: q,
        }
    }

    pub fn frequency_response_pair(freq_hz: f64, sample_rate: f64) -> ((f64, f64), (f64, f64)) {
        let w = TAU * freq_hz / sample_rate;
        let z2_re = cos_f64(-2.0 * w);
        let z2_im = sin_f64(-2.0 * w);

        let mut ha = (cos_f64(-w), sin_f64(-w));
        for &c in &NIEMITALO_BRANCH_A_COEFFS {
            let num = (c - z2_re, -z2_im);
            let den = (1.0 - c * z2_re, -c * z2_im);
            let sec = complex_div(num, den);
            ha = complex_mul(ha, sec);
        }

        let mut hb = (1.0, 0.0);
        for &c in &NIEMITALO_BRANCH_B_COEFFS {
            let num = (c - z2_re, -z2_im);
            let den = (1.0 - c * z2_re, -c * z2_im);
            let sec = complex_div(num, den);
            hb = complex_mul(hb, sec);
        }

        (hb, ha)
    }

    pub fn phase_difference_radians(freq_hz: f64, sample_rate: f64) -> f64 {
        let (hb, ha) = Self::frequency_response_pair(freq_hz, sample_rate);
        let ratio = complex_div(hb, ha);
        atan2_f64(ratio.1, ratio.0)
    }

    pub fn phase_error_radians(freq_hz: f64, sample_rate: f64) -> f64 {
        let diff = Self::phase_difference_radians(freq_hz, sample_rate);
        fabs_f64(fabs_f64(diff) - FRAC_PI_2)
    }

    pub fn sideband_rejection_db(freq_hz: f64, sample_rate: f64) -> f64 {
        let err = Self::phase_error_radians(freq_hz, sample_rate);
        let img = fabs_f64(sin_f64(0.5 * err));
        let floor_val = if img < 1.0e-12 { 1.0e-12 } else { img };
        20.0 * log10_f64(1.0 / floor_val)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct QuadratureOscillator {
    phase: f64,
}

impl Default for QuadratureOscillator {
    fn default() -> Self {
        Self::new()
    }
}

impl QuadratureOscillator {
    pub fn new() -> Self {
        Self { phase: 0.0 }
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    pub fn phase_radians(&self) -> f64 {
        self.phase
    }

    pub fn set_phase_radians(&mut self, phase: f64) {
        self.phase = wrap_radians_f64(phase);
    }

    pub fn advance(&mut self, freq_hz: f64, sample_rate: f64) -> (f64, f64) {
        let out = (cos_f64(self.phase), sin_f64(self.phase));
        let safe_sr = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };
        let safe_freq = if freq_hz.is_finite() { freq_hz } else { 0.0 };
        self.phase = wrap_radians_f64(self.phase + TAU * safe_freq / safe_sr);
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    coeff: f64,
    prev_in: f64,
    prev_out: f64,
}

impl DcBlocker {
    fn new(sample_rate: f64) -> Self {
        let coeff = compute_dc_blocker_coeff(sample_rate);
        Self {
            coeff,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn set_sample_rate(&mut self, sample_rate: f64) {
        self.coeff = compute_dc_blocker_coeff(sample_rate);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = input - self.prev_in + self.coeff * self.prev_out;
        self.prev_in = input;
        self.prev_out = out;
        out
    }
}

#[derive(Debug, Clone)]
struct FeedbackDelayLine {
    buffer: [f64; FEEDBACK_BUFFER_LEN],
    write_idx: usize,
}

impl FeedbackDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; FEEDBACK_BUFFER_LEN],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer = [0.0; FEEDBACK_BUFFER_LEN];
        self.write_idx = 0;
    }

    fn read(&self, delay_samples: usize) -> f64 {
        let clamped = delay_samples.clamp(1, FEEDBACK_BUFFER_LEN);
        let read_idx = (self.write_idx + FEEDBACK_BUFFER_LEN - clamped) % FEEDBACK_BUFFER_LEN;
        self.buffer[read_idx]
    }

    fn push(&mut self, sample: f64) {
        self.buffer[self.write_idx] = sample;
        self.write_idx = (self.write_idx + 1) % FEEDBACK_BUFFER_LEN;
    }
}

#[derive(Debug, Clone)]
struct ShifterChannelState {
    hilbert: HilbertAllpassNetwork,
    oscillator: QuadratureOscillator,
    dc_blocker: DcBlocker,
    feedback_line: FeedbackDelayLine,
    last_i: f64,
    last_q: f64,
    last_envelope: f64,
}

impl ShifterChannelState {
    fn new(sample_rate: f64) -> Self {
        Self {
            hilbert: HilbertAllpassNetwork::new(),
            oscillator: QuadratureOscillator::new(),
            dc_blocker: DcBlocker::new(sample_rate),
            feedback_line: FeedbackDelayLine::new(),
            last_i: 0.0,
            last_q: 0.0,
            last_envelope: 0.0,
        }
    }

    fn set_sample_rate(&mut self, sample_rate: f64) {
        self.dc_blocker.set_sample_rate(sample_rate);
    }

    fn reset(&mut self) {
        self.hilbert.reset();
        self.oscillator.reset();
        self.dc_blocker.reset();
        self.feedback_line.reset();
        self.last_i = 0.0;
        self.last_q = 0.0;
        self.last_envelope = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct HilbertFrequencyShifterDsp {
    config: HilbertShifterConfig,
    left: ShifterChannelState,
    right: ShifterChannelState,
    smooth_coeff: f64,
    current_shift_left: f64,
    current_shift_right: f64,
    current_mix: f64,
    current_feedback: f64,
    current_output_gain: f64,
    processed_frames: u64,
    sanitized_non_finite_count: u64,
}

impl Default for HilbertFrequencyShifterDsp {
    fn default() -> Self {
        let config = HilbertShifterConfig::default();
        Self::new_unchecked(config)
    }
}

impl HilbertFrequencyShifterDsp {
    pub fn new(config: HilbertShifterConfig) -> Result<Self, HilbertShifterError> {
        config.validate()?;
        Ok(Self::new_unchecked(config))
    }

    fn new_unchecked(config: HilbertShifterConfig) -> Self {
        let (target_left, target_right) = target_channel_shifts(&config);
        Self {
            left: ShifterChannelState::new(config.sample_rate),
            right: ShifterChannelState::new(config.sample_rate),
            smooth_coeff: compute_smoothing_coeff(config.smoothing_ms, config.sample_rate),
            current_shift_left: target_left,
            current_shift_right: target_right,
            current_mix: config.mix,
            current_feedback: config.feedback,
            current_output_gain: config.output_gain,
            config,
            processed_frames: 0,
            sanitized_non_finite_count: 0,
        }
    }

    pub fn from_sample_rate(sample_rate: f64) -> Result<Self, HilbertShifterError> {
        let config = HilbertShifterConfig {
            sample_rate,
            ..HilbertShifterConfig::default()
        };
        Self::new(config)
    }

    pub fn config(&self) -> HilbertShifterConfig {
        self.config
    }

    pub fn set_config(&mut self, config: HilbertShifterConfig) -> Result<(), HilbertShifterError> {
        config.validate()?;
        self.left.set_sample_rate(config.sample_rate);
        self.right.set_sample_rate(config.sample_rate);
        self.smooth_coeff = compute_smoothing_coeff(config.smoothing_ms, config.sample_rate);
        self.config = config;
        if self.config.smoothing_ms == 0.0 {
            self.snap_parameters();
        }
        Ok(())
    }

    pub fn set_shift_hz(&mut self, shift_hz: f64) -> Result<(), HilbertShifterError> {
        let mut next = self.config;
        next.shift_hz = shift_hz;
        self.set_config(next)
    }

    pub fn set_stereo_offset_hz(&mut self, offset_hz: f64) -> Result<(), HilbertShifterError> {
        let mut next = self.config;
        next.stereo_offset_hz = offset_hz;
        self.set_config(next)
    }

    pub fn set_feedback(&mut self, feedback: f64) -> Result<(), HilbertShifterError> {
        let mut next = self.config;
        next.feedback = feedback;
        self.set_config(next)
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), HilbertShifterError> {
        let mut next = self.config;
        next.mix = mix;
        self.set_config(next)
    }

    pub fn set_output_gain(&mut self, output_gain: f64) -> Result<(), HilbertShifterError> {
        let mut next = self.config;
        next.output_gain = output_gain;
        self.set_config(next)
    }

    pub fn set_sideband_mode(&mut self, mode: SidebandMode) {
        self.config.sideband_mode = mode;
    }

    pub fn snap_parameters(&mut self) {
        let (target_left, target_right) = target_channel_shifts(&self.config);
        self.current_shift_left = target_left;
        self.current_shift_right = target_right;
        self.current_mix = self.config.mix;
        self.current_feedback = self.config.feedback;
        self.current_output_gain = self.config.output_gain;
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.snap_parameters();
        self.processed_frames = 0;
        self.sanitized_non_finite_count = 0;
    }

    pub fn telemetry(&self) -> HilbertShifterTelemetry {
        HilbertShifterTelemetry {
            current_shift_hz_left: self.current_shift_left,
            current_shift_hz_right: self.current_shift_right,
            current_mix: self.current_mix,
            current_feedback: self.current_feedback,
            current_output_gain: self.current_output_gain,
            last_i_left: self.left.last_i,
            last_q_left: self.left.last_q,
            last_envelope_left: self.left.last_envelope,
            last_i_right: self.right.last_i,
            last_q_right: self.right.last_q,
            last_envelope_right: self.right.last_envelope,
            processed_frames: self.processed_frames,
            sanitized_non_finite_count: self.sanitized_non_finite_count,
        }
    }

    fn update_smoothed_parameters(&mut self) {
        let (target_left, target_right) = target_channel_shifts(&self.config);
        let c = self.smooth_coeff;
        if c <= 0.0 {
            self.current_shift_left = target_left;
            self.current_shift_right = target_right;
            self.current_mix = self.config.mix;
            self.current_feedback = self.config.feedback;
            self.current_output_gain = self.config.output_gain;
        } else {
            self.current_shift_left += c * (target_left - self.current_shift_left);
            self.current_shift_right += c * (target_right - self.current_shift_right);
            self.current_mix += c * (self.config.mix - self.current_mix);
            self.current_feedback += c * (self.config.feedback - self.current_feedback);
            self.current_output_gain += c * (self.config.output_gain - self.current_output_gain);
        }
    }

    fn sanitize(&mut self, value: f64) -> f64 {
        if value.is_finite() {
            value
        } else {
            self.sanitized_non_finite_count = self.sanitized_non_finite_count.saturating_add(1);
            0.0
        }
    }

    fn modulate_analytic(
        analytic: AnalyticSample,
        carrier_cos: f64,
        carrier_sin: f64,
        mode: SidebandMode,
        blend: f64,
    ) -> f64 {
        match mode {
            SidebandMode::Upper => {
                analytic.in_phase * carrier_cos - analytic.quadrature * carrier_sin
            }
            SidebandMode::Lower => {
                analytic.in_phase * carrier_cos + analytic.quadrature * carrier_sin
            }
            SidebandMode::DualBlend => {
                let upper = analytic.in_phase * carrier_cos - analytic.quadrature * carrier_sin;
                let lower = analytic.in_phase * carrier_cos + analytic.quadrature * carrier_sin;
                let b = blend.clamp(0.0, 1.0);
                lower * (1.0 - b) + upper * b
            }
            SidebandMode::RingMod => analytic.in_phase * carrier_cos,
        }
    }

    fn condition_feedback(&self, sample: f64) -> f64 {
        if self.config.soft_clip_feedback {
            tanh_approx_f64(sample)
        } else {
            sample.clamp(-4.0, 4.0)
        }
    }

    pub fn process_sample_mono(&mut self, input: f64) -> f64 {
        self.update_smoothed_parameters();
        let dry = self.sanitize(input);
        let fb_raw = match self.config.feedback_routing {
            FeedbackRouting::Disabled => 0.0,
            FeedbackRouting::SelfFeedback | FeedbackRouting::CrossFeedback => {
                self.left
                    .feedback_line
                    .read(self.config.feedback_delay_samples)
                    * self.current_feedback
            }
        };
        let shaped_in = dry + self.condition_feedback(fb_raw);
        let analytic = self.left.hilbert.process(shaped_in);
        let (carrier_cos, carrier_sin) = self
            .left
            .oscillator
            .advance(self.current_shift_left, self.config.sample_rate);
        let mut wet = Self::modulate_analytic(
            analytic,
            carrier_cos,
            carrier_sin,
            self.config.sideband_mode,
            self.config.sideband_blend,
        );
        if self.config.enable_dc_blocker {
            wet = self.left.dc_blocker.process(wet);
        }
        let wet_clean = self.sanitize(wet);
        self.left.feedback_line.push(wet_clean);
        self.left.last_i = analytic.in_phase;
        self.left.last_q = analytic.quadrature;
        self.left.last_envelope = analytic.envelope();
        self.processed_frames = self.processed_frames.saturating_add(1);
        (dry * (1.0 - self.current_mix) + wet_clean * self.current_mix) * self.current_output_gain
    }

    pub fn process_sample_stereo(&mut self, input_l: f64, input_r: f64) -> (f64, f64) {
        self.update_smoothed_parameters();
        let dry_l = self.sanitize(input_l);
        let dry_r = self.sanitize(input_r);

        let delay = self.config.feedback_delay_samples;
        let fb_l_raw = self.left.feedback_line.read(delay);
        let fb_r_raw = self.right.feedback_line.read(delay);
        let (fb_in_l, fb_in_r) = match self.config.feedback_routing {
            FeedbackRouting::Disabled => (0.0, 0.0),
            FeedbackRouting::SelfFeedback => (
                fb_l_raw * self.current_feedback,
                fb_r_raw * self.current_feedback,
            ),
            FeedbackRouting::CrossFeedback => (
                fb_r_raw * self.current_feedback,
                fb_l_raw * self.current_feedback,
            ),
        };

        let shaped_l = dry_l + self.condition_feedback(fb_in_l);
        let shaped_r = dry_r + self.condition_feedback(fb_in_r);

        let analytic_l = self.left.hilbert.process(shaped_l);
        let analytic_r = self.right.hilbert.process(shaped_r);

        let (cos_l, sin_l) = self
            .left
            .oscillator
            .advance(self.current_shift_left, self.config.sample_rate);
        let (cos_r, sin_r) = self
            .right
            .oscillator
            .advance(self.current_shift_right, self.config.sample_rate);

        let mut wet_l = Self::modulate_analytic(
            analytic_l,
            cos_l,
            sin_l,
            self.config.sideband_mode,
            self.config.sideband_blend,
        );
        let mut wet_r = Self::modulate_analytic(
            analytic_r,
            cos_r,
            sin_r,
            self.config.sideband_mode,
            self.config.sideband_blend,
        );

        if self.config.enable_dc_blocker {
            wet_l = self.left.dc_blocker.process(wet_l);
            wet_r = self.right.dc_blocker.process(wet_r);
        }

        let wet_l_clean = self.sanitize(wet_l);
        let wet_r_clean = self.sanitize(wet_r);

        self.left.feedback_line.push(wet_l_clean);
        self.right.feedback_line.push(wet_r_clean);

        self.left.last_i = analytic_l.in_phase;
        self.left.last_q = analytic_l.quadrature;
        self.left.last_envelope = analytic_l.envelope();

        self.right.last_i = analytic_r.in_phase;
        self.right.last_q = analytic_r.quadrature;
        self.right.last_envelope = analytic_r.envelope();

        self.processed_frames = self.processed_frames.saturating_add(1);

        let out_l = (dry_l * (1.0 - self.current_mix) + wet_l_clean * self.current_mix)
            * self.current_output_gain;
        let out_r = (dry_r * (1.0 - self.current_mix) + wet_r_clean * self.current_mix)
            * self.current_output_gain;
        (out_l, out_r)
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample as f64) as f32;
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), HilbertShifterError> {
        if left.len() != right.len() {
            return Err(HilbertShifterError::InvalidBlockLength);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_sample_stereo(left[idx] as f64, right[idx] as f64);
            left[idx] = out_l as f32;
            right[idx] = out_r as f32;
        }
        Ok(())
    }

    pub fn process_analytic_mono(&mut self, input: f64) -> AnalyticSample {
        let clean = self.sanitize(input);
        let analytic = self.left.hilbert.process(clean);
        self.left.last_i = analytic.in_phase;
        self.left.last_q = analytic.quadrature;
        self.left.last_envelope = analytic.envelope();
        self.processed_frames = self.processed_frames.saturating_add(1);
        analytic
    }
}

fn target_channel_shifts(config: &HilbertShifterConfig) -> (f64, f64) {
    let nyquist = 0.5 * config.sample_rate;
    let left = (config.shift_hz - 0.5 * config.stereo_offset_hz).clamp(-nyquist, nyquist);
    let right = (config.shift_hz + 0.5 * config.stereo_offset_hz).clamp(-nyquist, nyquist);
    (left, right)
}

fn compute_smoothing_coeff(smoothing_ms: f64, sample_rate: f64) -> f64 {
    if !smoothing_ms.is_finite() || smoothing_ms <= 0.0 {
        return 0.0;
    }
    let tau_samples = (smoothing_ms * 0.001) * sample_rate;
    if tau_samples <= 1.0 {
        0.0
    } else {
        (1.0 - exp_f64(-1.0 / tau_samples)).clamp(0.0, 1.0)
    }
}

fn compute_dc_blocker_coeff(sample_rate: f64) -> f64 {
    let safe_sr = if sample_rate.is_finite() && sample_rate > 0.0 {
        sample_rate
    } else {
        48_000.0
    };
    exp_f64(-TAU * DC_BLOCK_CUTOFF_HZ / safe_sr).clamp(0.9, 0.9999)
}

fn fabs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if x < f { f - 1.0 } else { f }
}

fn wrap_radians_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let mut v = x;
    if fabs_f64(v) > 1.0e12 {
        v = 0.0;
    }
    let k = floor_f64((v + PI) / TAU);
    v - k * TAU
}

fn sin_poly_reduced(x: f64) -> f64 {
    let x2 = x * x;
    x * (1.0
        + x2 * (-1.0 / 6.0
            + x2 * (1.0 / 120.0
                + x2 * (-1.0 / 5_040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))))
}

fn cos_poly_reduced(x: f64) -> f64 {
    let x2 = x * x;
    1.0 + x2
        * (-0.5
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0
                    + x2 * (1.0 / 40_320.0 + x2 * (-1.0 / 3_628_800.0 + x2 / 479_001_600.0)))))
}

pub fn sin_f64(x: f64) -> f64 {
    let r = wrap_radians_f64(x);
    let abs_r = fabs_f64(r);
    if abs_r <= FRAC_PI_4 {
        sin_poly_reduced(r)
    } else if abs_r <= 3.0 * FRAC_PI_4 {
        if r > 0.0 {
            cos_poly_reduced(r - FRAC_PI_2)
        } else {
            -cos_poly_reduced(r + FRAC_PI_2)
        }
    } else if r > 0.0 {
        -sin_poly_reduced(r - PI)
    } else {
        -sin_poly_reduced(r + PI)
    }
}

pub fn cos_f64(x: f64) -> f64 {
    let r = wrap_radians_f64(x);
    let abs_r = fabs_f64(r);
    if abs_r <= FRAC_PI_4 {
        cos_poly_reduced(r)
    } else if abs_r <= 3.0 * FRAC_PI_4 {
        if r > 0.0 {
            -sin_poly_reduced(r - FRAC_PI_2)
        } else {
            sin_poly_reduced(r + FRAC_PI_2)
        }
    } else if r > 0.0 {
        -cos_poly_reduced(r - PI)
    } else {
        -cos_poly_reduced(r + PI)
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    let k_f = floor_f64(x / LN_2 + 0.5);
    let k = k_f as i32;
    let r = x - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut idx = 1;
    while idx <= 16 {
        term *= r / (idx as f64);
        sum += term;
        idx += 1;
    }
    let pow2 = f64::from_bits(((k + 1023) as u64) << 52);
    sum * pow2
}

fn tanh_approx_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut idx = 0;
    while idx < 6 {
        guess = 0.5 * (guess + x / guess);
        idx += 1;
    }
    guess
}

fn atan_poly_reduced(x: f64) -> f64 {
    let x2 = x * x;
    x * (1.0
        + x2 * (-1.0 / 3.0
            + x2 * (1.0 / 5.0
                + x2 * (-1.0 / 7.0
                    + x2 * (1.0 / 9.0 + x2 * (-1.0 / 11.0 + x2 * (1.0 / 13.0 - x2 / 15.0)))))))
}

fn atan_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 };
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let mut a = fabs_f64(x);
    let mut inverted = false;
    if a > 1.0 {
        a = 1.0 / a;
        inverted = true;
    }
    let tan_pi_8 = SQRT_2 - 1.0;
    let angle = if a > tan_pi_8 {
        let reduced = (a - 1.0) / (a + 1.0);
        FRAC_PI_4 + atan_poly_reduced(reduced)
    } else {
        atan_poly_reduced(a)
    };
    let res = if inverted { FRAC_PI_2 - angle } else { angle };
    sign * res
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            atan_f64(y / x) + PI
        } else {
            atan_f64(y / x) - PI
        }
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let mut exp = (((bits >> 52) & 0x7ff) as i32) - 1023;
    let mut mant = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if mant > SQRT_2 {
        mant *= 0.5;
        exp += 1;
    }
    let u = (mant - 1.0) / (mant + 1.0);
    let u2 = u * u;
    let poly = u
        * (1.0
            + u2 * (1.0 / 3.0
                + u2 * (1.0 / 5.0 + u2 * (1.0 / 7.0 + u2 * (1.0 / 9.0 + u2 / 11.0)))));
    2.0 * poly + (exp as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn complex_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

fn complex_div(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let denom = b.0 * b.0 + b.1 * b.1;
    if denom <= 1.0e-30 {
        (0.0, 0.0)
    } else {
        (
            (a.0 * b.0 + a.1 * b.1) / denom,
            (a.1 * b.0 - a.0 * b.1) / denom,
        )
    }
}

#[cfg(test)]
mod tests;
