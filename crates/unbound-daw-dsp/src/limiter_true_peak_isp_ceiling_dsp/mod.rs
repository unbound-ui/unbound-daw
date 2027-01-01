#![no_std]

use core::fmt;

const OVERSAMPLING_FACTOR: usize = 4;
const POLYPHASE_TAPS_PER_PHASE: usize = 12;
const DETECTOR_GROUP_DELAY_SAMPLES: usize = 5;
const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const MAX_AUDIO_DELAY_SAMPLES: usize = MAX_LOOKAHEAD_SAMPLES + DETECTOR_GROUP_DELAY_SAMPLES;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CEILING_DBTP: f64 = -30.0;
const MAX_CEILING_DBTP: f64 = 0.0;
const MIN_INPUT_GAIN_DB: f64 = -24.0;
const MAX_INPUT_GAIN_DB: f64 = 36.0;
const MAX_HOLD_MS: f64 = 500.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 5_000.0;
const MAX_SAFETY_MARGIN_DB: f64 = 3.0;
const SILENCE_FLOOR_DBTP: f64 = -120.0;
const SILENCE_FLOOR_LINEAR: f64 = 1.0e-6;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const MAX_SAFE_INPUT_AMPLITUDE: f64 = 1.0e6;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const LOG10_E: f64 = core::f64::consts::LOG10_E;
const SQRT_2: f64 = core::f64::consts::SQRT_2;

const POLYPHASE_FIR_4X_COEFFS: [[f64; POLYPHASE_TAPS_PER_PHASE]; OVERSAMPLING_FACTOR] = [
    [
        0.000000000000000,
        0.000000000000000,
        0.000000000000000,
        0.000000000000000,
        0.000000000000000,
        1.000000000000000,
        0.000000000000000,
        0.000000000000000,
        0.000000000000000,
        0.000000000000000,
        0.000000000000000,
        0.000000000000000,
    ],
    [
        -0.000254911931911,
        0.002582298364069,
        -0.011933246631569,
        0.039881861722936,
        -0.124488661591840,
        0.858135744985943,
        0.321967107831542,
        -0.127730387659700,
        0.061286636712721,
        -0.026719126181191,
        0.009126034842629,
        -0.001853350463628,
    ],
    [
        -0.001488172529726,
        0.008237368735128,
        -0.027095512371672,
        0.070493953118599,
        -0.172472959746219,
        0.622325322793889,
        0.622325322793889,
        -0.172472959746219,
        0.070493953118599,
        -0.027095512371672,
        0.008237368735128,
        -0.001488172529726,
    ],
    [
        -0.001853350463628,
        0.009126034842629,
        -0.026719126181191,
        0.061286636712721,
        -0.127730387659700,
        0.321967107831542,
        0.858135744985943,
        -0.124488661591840,
        0.039881861722936,
        -0.011933246631569,
        0.002582298364069,
        -0.000254911931911,
    ],
];

pub fn oversampling_factor() -> usize {
    OVERSAMPLING_FACTOR
}

pub fn polyphase_taps_per_phase() -> usize {
    POLYPHASE_TAPS_PER_PHASE
}

pub fn detector_group_delay_samples() -> usize {
    DETECTOR_GROUP_DELAY_SAMPLES
}

pub fn max_lookahead_samples() -> usize {
    MAX_LOOKAHEAD_SAMPLES
}

pub fn silence_floor_dbtp() -> f64 {
    SILENCE_FLOOR_DBTP
}

pub fn polyphase_fir_phase_coeffs(phase: usize) -> Option<[f64; POLYPHASE_TAPS_PER_PHASE]> {
    if phase < OVERSAMPLING_FACTOR {
        Some(POLYPHASE_FIR_4X_COEFFS[phase])
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TruePeakLimiterError {
    InvalidSampleRate,
    InvalidCeilingDbtp,
    InvalidInputGainDb,
    InvalidLookaheadSamples,
    InvalidLookaheadMs,
    InvalidHoldMs,
    InvalidReleaseMs,
    InvalidStereoLinkAmount,
    InvalidSafetyMarginDb,
    BlockLengthMismatch,
}

impl fmt::Display for TruePeakLimiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有效有限值且位于 8000 至 384000 赫兹之间",
            Self::InvalidCeilingDbtp => "天花板电平必须为有限值且位于负 30 至 0 真峰值分贝之间",
            Self::InvalidInputGainDb => "输入驱动增益必须为有限值且位于负 24 至正 36 分贝之间",
            Self::InvalidLookaheadSamples => "前瞻缓冲采样数超出固定容量上限",
            Self::InvalidLookaheadMs => "前瞻时间必须为非负有限值且换算采样数不得超过容量上限",
            Self::InvalidHoldMs => "峰值保持时间必须为有限值且位于 0 至 500 毫秒之间",
            Self::InvalidReleaseMs => "释放时间必须为有限值且位于 1 至 5000 毫秒之间",
            Self::InvalidStereoLinkAmount => "立体声联动权重必须为有限值且位于 0 至 1 之间",
            Self::InvalidSafetyMarginDb => "安全裕量必须为有限值且位于 0 至 3 分贝之间",
            Self::BlockLengthMismatch => "左右声道输入与输出缓冲长度必须完全一致",
        };
        f.write_str(message)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    LinkedMax,
    Unlinked,
    WeightedLink,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TruePeakLimiterConfig {
    pub sample_rate_hz: f64,
    pub ceiling_dbtp: f64,
    pub input_gain_db: f64,
    pub lookahead_samples: usize,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub stereo_link_mode: StereoLinkMode,
    pub stereo_link_amount: f64,
    pub safety_margin_db: f64,
    pub enable_hard_safety_clip: bool,
}

impl Default for TruePeakLimiterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            ceiling_dbtp: -1.0,
            input_gain_db: 0.0,
            lookahead_samples: 64,
            hold_ms: 2.0,
            release_ms: 80.0,
            stereo_link_mode: StereoLinkMode::LinkedMax,
            stereo_link_amount: 1.0,
            safety_margin_db: 0.05,
            enable_hard_safety_clip: true,
        }
    }
}

impl TruePeakLimiterConfig {
    pub fn validate(&self) -> Result<(), TruePeakLimiterError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if !self.ceiling_dbtp.is_finite()
            || self.ceiling_dbtp < MIN_CEILING_DBTP
            || self.ceiling_dbtp > MAX_CEILING_DBTP
        {
            return Err(TruePeakLimiterError::InvalidCeilingDbtp);
        }
        if !self.input_gain_db.is_finite()
            || self.input_gain_db < MIN_INPUT_GAIN_DB
            || self.input_gain_db > MAX_INPUT_GAIN_DB
        {
            return Err(TruePeakLimiterError::InvalidInputGainDb);
        }
        if self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(TruePeakLimiterError::InvalidLookaheadSamples);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < 0.0 || self.hold_ms > MAX_HOLD_MS {
            return Err(TruePeakLimiterError::InvalidHoldMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(TruePeakLimiterError::InvalidReleaseMs);
        }
        if !self.stereo_link_amount.is_finite()
            || self.stereo_link_amount < 0.0
            || self.stereo_link_amount > 1.0
        {
            return Err(TruePeakLimiterError::InvalidStereoLinkAmount);
        }
        if !self.safety_margin_db.is_finite()
            || self.safety_margin_db < 0.0
            || self.safety_margin_db > MAX_SAFETY_MARGIN_DB
        {
            return Err(TruePeakLimiterError::InvalidSafetyMarginDb);
        }
        Ok(())
    }

    pub fn with_lookahead_ms(mut self, lookahead_ms: f64) -> Result<Self, TruePeakLimiterError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if !lookahead_ms.is_finite() || lookahead_ms < 0.0 {
            return Err(TruePeakLimiterError::InvalidLookaheadMs);
        }
        let samples_f = (lookahead_ms * 0.001) * self.sample_rate_hz;
        if !samples_f.is_finite() || samples_f < 0.0 {
            return Err(TruePeakLimiterError::InvalidLookaheadMs);
        }
        let rounded = round_non_negative_f64_to_usize(samples_f);
        if rounded > MAX_LOOKAHEAD_SAMPLES {
            return Err(TruePeakLimiterError::InvalidLookaheadMs);
        }
        self.lookahead_samples = rounded;
        Ok(self)
    }

    pub fn ceiling_linear(&self) -> f64 {
        dbtp_to_linear(self.ceiling_dbtp)
    }

    pub fn effective_ceiling_dbtp(&self) -> f64 {
        self.ceiling_dbtp - self.safety_margin_db
    }

    pub fn effective_ceiling_linear(&self) -> f64 {
        dbtp_to_linear(self.effective_ceiling_dbtp())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterFrameMetrics {
    pub input_sample_peak_linear: f64,
    pub input_true_peak_linear: f64,
    pub input_true_peak_dbtp: f64,
    pub output_peak_linear: f64,
    pub gain_reduction_db: f64,
    pub applied_gain_left: f64,
    pub applied_gain_right: f64,
    pub is_limiting: bool,
    pub isp_exceeded_sample_peak: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterTelemetry {
    pub frames_processed: u64,
    pub limiting_frames: u64,
    pub isp_frames_detected: u64,
    pub max_input_true_peak_dbtp: f64,
    pub max_gain_reduction_db: f64,
    pub sanitized_sample_count: u64,
    pub hard_clip_interventions: u64,
}

impl Default for LimiterTelemetry {
    fn default() -> Self {
        Self {
            frames_processed: 0,
            limiting_frames: 0,
            isp_frames_detected: 0,
            max_input_true_peak_dbtp: SILENCE_FLOOR_DBTP,
            max_gain_reduction_db: 0.0,
            sanitized_sample_count: 0,
            hard_clip_interventions: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PolyphaseFir4x {
    history: [f64; POLYPHASE_TAPS_PER_PHASE],
    write_index: usize,
    sanitized_count: u64,
}

impl Default for PolyphaseFir4x {
    fn default() -> Self {
        Self::new()
    }
}

impl PolyphaseFir4x {
    pub fn new() -> Self {
        Self {
            history: [0.0; POLYPHASE_TAPS_PER_PHASE],
            write_index: 0,
            sanitized_count: 0,
        }
    }

    pub fn reset(&mut self) {
        self.history = [0.0; POLYPHASE_TAPS_PER_PHASE];
        self.write_index = 0;
    }

    pub fn sanitized_sample_count(&self) -> u64 {
        self.sanitized_count
    }

    pub fn process_sample(&mut self, sample: f32) -> [f64; OVERSAMPLING_FACTOR] {
        let clean = sanitize_sample_f64(sample as f64, &mut self.sanitized_count);
        self.history[self.write_index] = clean;
        let newest_index = self.write_index;
        self.write_index += 1;
        if self.write_index >= POLYPHASE_TAPS_PER_PHASE {
            self.write_index = 0;
        }

        let mut out = [0.0; OVERSAMPLING_FACTOR];
        let mut phase = 0usize;
        while phase < OVERSAMPLING_FACTOR {
            let coeffs = &POLYPHASE_FIR_4X_COEFFS[phase];
            let mut acc = 0.0;
            let mut tap = 0usize;
            while tap < POLYPHASE_TAPS_PER_PHASE {
                let idx = if newest_index >= tap {
                    newest_index - tap
                } else {
                    newest_index + POLYPHASE_TAPS_PER_PHASE - tap
                };
                acc += self.history[idx] * coeffs[tap];
                tap += 1;
            }
            out[phase] = if !acc.is_finite() || acc.abs() < DENORMAL_THRESHOLD {
                0.0
            } else {
                acc
            };
            phase += 1;
        }
        out
    }

    pub fn peak_abs_sample(&mut self, sample: f32) -> f64 {
        let sub = self.process_sample(sample);
        let mut peak = 0.0;
        let mut idx = 0usize;
        while idx < OVERSAMPLING_FACTOR {
            let mag = sub[idx].abs();
            if mag > peak {
                peak = mag;
            }
            idx += 1;
        }
        peak
    }

    pub fn peak_dbtp_sample(&mut self, sample: f32) -> f64 {
        linear_to_dbtp(self.peak_abs_sample(sample))
    }
}

#[derive(Debug, Clone)]
pub struct StereoTruePeakMeter4x {
    left_fir: PolyphaseFir4x,
    right_fir: PolyphaseFir4x,
    peak_hold_left_linear: f64,
    peak_hold_right_linear: f64,
    isp_frames_detected: u64,
    frames_measured: u64,
}

impl Default for StereoTruePeakMeter4x {
    fn default() -> Self {
        Self::new()
    }
}

impl StereoTruePeakMeter4x {
    pub fn new() -> Self {
        Self {
            left_fir: PolyphaseFir4x::new(),
            right_fir: PolyphaseFir4x::new(),
            peak_hold_left_linear: 0.0,
            peak_hold_right_linear: 0.0,
            isp_frames_detected: 0,
            frames_measured: 0,
        }
    }

    pub fn reset(&mut self) {
        self.left_fir.reset();
        self.right_fir.reset();
        self.peak_hold_left_linear = 0.0;
        self.peak_hold_right_linear = 0.0;
        self.isp_frames_detected = 0;
        self.frames_measured = 0;
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f64, f64) {
        let sub_l = self.left_fir.process_sample(left);
        let sub_r = self.right_fir.process_sample(right);
        let sample_peak_l = sub_l[0].abs();
        let sample_peak_r = sub_r[0].abs();
        let tp_l = max_abs_4(&sub_l);
        let tp_r = max_abs_4(&sub_r);

        if tp_l > self.peak_hold_left_linear {
            self.peak_hold_left_linear = tp_l;
        }
        if tp_r > self.peak_hold_right_linear {
            self.peak_hold_right_linear = tp_r;
        }
        if tp_l > sample_peak_l + 1.0e-6 || tp_r > sample_peak_r + 1.0e-6 {
            self.isp_frames_detected = self.isp_frames_detected.saturating_add(1);
        }
        self.frames_measured = self.frames_measured.saturating_add(1);
        (tp_l, tp_r)
    }

    pub fn peak_hold_left_linear(&self) -> f64 {
        self.peak_hold_left_linear
    }

    pub fn peak_hold_right_linear(&self) -> f64 {
        self.peak_hold_right_linear
    }

    pub fn peak_hold_linked_linear(&self) -> f64 {
        max_f64(self.peak_hold_left_linear, self.peak_hold_right_linear)
    }

    pub fn peak_hold_linked_dbtp(&self) -> f64 {
        linear_to_dbtp(self.peak_hold_linked_linear())
    }

    pub fn isp_frames_detected(&self) -> u64 {
        self.isp_frames_detected
    }

    pub fn frames_measured(&self) -> u64 {
        self.frames_measured
    }

    pub fn sanitized_sample_count(&self) -> u64 {
        self.left_fir.sanitized_sample_count() + self.right_fir.sanitized_sample_count()
    }
}

#[derive(Debug, Clone)]
pub struct FixedAudioDelayLine {
    buffer: [f32; MAX_AUDIO_DELAY_SAMPLES + 1],
    delay_samples: usize,
    write_index: usize,
    sanitized_count: u64,
}

impl FixedAudioDelayLine {
    pub fn new(delay_samples: usize) -> Result<Self, TruePeakLimiterError> {
        if delay_samples > MAX_AUDIO_DELAY_SAMPLES {
            return Err(TruePeakLimiterError::InvalidLookaheadSamples);
        }
        Ok(Self {
            buffer: [0.0; MAX_AUDIO_DELAY_SAMPLES + 1],
            delay_samples,
            write_index: 0,
            sanitized_count: 0,
        })
    }

    pub fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    pub fn set_delay_samples(&mut self, delay_samples: usize) -> Result<(), TruePeakLimiterError> {
        if delay_samples > MAX_AUDIO_DELAY_SAMPLES {
            return Err(TruePeakLimiterError::InvalidLookaheadSamples);
        }
        self.delay_samples = delay_samples;
        self.reset();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.buffer = [0.0; MAX_AUDIO_DELAY_SAMPLES + 1];
        self.write_index = 0;
    }

    pub fn sanitized_sample_count(&self) -> u64 {
        self.sanitized_count
    }

    pub fn push_pop(&mut self, sample: f32) -> f32 {
        let clean = sanitize_sample_f32(sample, &mut self.sanitized_count);
        if self.delay_samples == 0 {
            return clean;
        }
        let ring_len = self.delay_samples + 1;
        self.buffer[self.write_index] = clean;
        let read_index = if self.write_index + 1 >= ring_len {
            0
        } else {
            self.write_index + 1
        };
        let delayed = self.buffer[read_index];
        self.write_index = read_index;
        delayed
    }
}

#[derive(Debug, Clone, Copy)]
struct PeakHoldReleaseEnvelope {
    envelope: f64,
    hold_counter: usize,
    hold_samples: usize,
    release_coeff: f64,
}

impl PeakHoldReleaseEnvelope {
    fn new(hold_samples: usize, release_coeff: f64) -> Self {
        Self {
            envelope: 0.0,
            hold_counter: 0,
            hold_samples,
            release_coeff,
        }
    }

    fn reset(&mut self) {
        self.envelope = 0.0;
        self.hold_counter = 0;
    }

    fn update_params(&mut self, hold_samples: usize, release_coeff: f64) {
        self.hold_samples = hold_samples;
        self.release_coeff = release_coeff;
    }

    fn process(&mut self, peak_linear: f64) -> f64 {
        let clean = if !peak_linear.is_finite() || peak_linear <= DENORMAL_THRESHOLD {
            0.0
        } else {
            peak_linear
        };
        if clean >= self.envelope {
            self.envelope = clean;
            self.hold_counter = self.hold_samples;
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
        } else {
            let next = self.release_coeff * self.envelope + (1.0 - self.release_coeff) * clean;
            self.envelope = if !next.is_finite() || next <= DENORMAL_THRESHOLD {
                0.0
            } else {
                next
            };
        }
        self.envelope
    }
}

#[derive(Debug, Clone)]
pub struct TruePeakCeilingLimiter {
    config: TruePeakLimiterConfig,
    input_gain_linear: f64,
    ceiling_linear: f64,
    effective_ceiling_linear: f64,
    detector_left: PolyphaseFir4x,
    detector_right: PolyphaseFir4x,
    delay_left: FixedAudioDelayLine,
    delay_right: FixedAudioDelayLine,
    envelope_left: PeakHoldReleaseEnvelope,
    envelope_right: PeakHoldReleaseEnvelope,
    last_metrics: LimiterFrameMetrics,
    telemetry: LimiterTelemetry,
    sanitized_count: u64,
}

impl TruePeakCeilingLimiter {
    pub fn new(config: TruePeakLimiterConfig) -> Result<Self, TruePeakLimiterError> {
        config.validate()?;
        let total_delay = DETECTOR_GROUP_DELAY_SAMPLES + config.lookahead_samples;
        let delay_left = FixedAudioDelayLine::new(total_delay)?;
        let delay_right = FixedAudioDelayLine::new(total_delay)?;
        let hold_samples = compute_effective_hold_samples(&config);
        let release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate_hz);
        Ok(Self {
            input_gain_linear: db_to_linear(config.input_gain_db),
            ceiling_linear: config.ceiling_linear(),
            effective_ceiling_linear: config.effective_ceiling_linear(),
            config,
            detector_left: PolyphaseFir4x::new(),
            detector_right: PolyphaseFir4x::new(),
            delay_left,
            delay_right,
            envelope_left: PeakHoldReleaseEnvelope::new(hold_samples, release_coeff),
            envelope_right: PeakHoldReleaseEnvelope::new(hold_samples, release_coeff),
            last_metrics: LimiterFrameMetrics {
                input_sample_peak_linear: 0.0,
                input_true_peak_linear: 0.0,
                input_true_peak_dbtp: SILENCE_FLOOR_DBTP,
                output_peak_linear: 0.0,
                gain_reduction_db: 0.0,
                applied_gain_left: 1.0,
                applied_gain_right: 1.0,
                is_limiting: false,
                isp_exceeded_sample_peak: false,
            },
            telemetry: LimiterTelemetry::default(),
            sanitized_count: 0,
        })
    }

    pub fn config(&self) -> TruePeakLimiterConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        DETECTOR_GROUP_DELAY_SAMPLES + self.config.lookahead_samples
    }

    pub fn last_metrics(&self) -> LimiterFrameMetrics {
        self.last_metrics
    }

    pub fn telemetry(&self) -> LimiterTelemetry {
        let mut snap = self.telemetry;
        snap.sanitized_sample_count = self.sanitized_sample_count();
        snap
    }

    pub fn sanitized_sample_count(&self) -> u64 {
        self.sanitized_count
            + self.detector_left.sanitized_sample_count()
            + self.detector_right.sanitized_sample_count()
            + self.delay_left.sanitized_sample_count()
            + self.delay_right.sanitized_sample_count()
    }

    pub fn reset(&mut self) {
        self.detector_left.reset();
        self.detector_right.reset();
        self.delay_left.reset();
        self.delay_right.reset();
        self.envelope_left.reset();
        self.envelope_right.reset();
        self.last_metrics = LimiterFrameMetrics {
            input_sample_peak_linear: 0.0,
            input_true_peak_linear: 0.0,
            input_true_peak_dbtp: SILENCE_FLOOR_DBTP,
            output_peak_linear: 0.0,
            gain_reduction_db: 0.0,
            applied_gain_left: 1.0,
            applied_gain_right: 1.0,
            is_limiting: false,
            isp_exceeded_sample_peak: false,
        };
        self.telemetry = LimiterTelemetry::default();
    }

    pub fn set_config(
        &mut self,
        config: TruePeakLimiterConfig,
    ) -> Result<(), TruePeakLimiterError> {
        config.validate()?;
        let new_total_delay = DETECTOR_GROUP_DELAY_SAMPLES + config.lookahead_samples;
        if new_total_delay != self.delay_left.delay_samples() {
            self.delay_left.set_delay_samples(new_total_delay)?;
            self.delay_right.set_delay_samples(new_total_delay)?;
        }
        let hold_samples = compute_effective_hold_samples(&config);
        let release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate_hz);
        self.envelope_left
            .update_params(hold_samples, release_coeff);
        self.envelope_right
            .update_params(hold_samples, release_coeff);
        self.input_gain_linear = db_to_linear(config.input_gain_db);
        self.ceiling_linear = config.ceiling_linear();
        self.effective_ceiling_linear = config.effective_ceiling_linear();
        self.config = config;
        Ok(())
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        let (out_l, _) = self.process_stereo_sample(input, input);
        out_l
    }

    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let clean_l = sanitize_sample_f32(left, &mut self.sanitized_count);
        let clean_r = sanitize_sample_f32(right, &mut self.sanitized_count);

        let driven_l = clamp_safe_f32((clean_l as f64) * self.input_gain_linear);
        let driven_r = clamp_safe_f32((clean_r as f64) * self.input_gain_linear);

        let sub_l = self.detector_left.process_sample(driven_l);
        let sub_r = self.detector_right.process_sample(driven_r);

        let sample_peak_l = sub_l[0].abs();
        let sample_peak_r = sub_r[0].abs();
        let tp_l = max_abs_4(&sub_l);
        let tp_r = max_abs_4(&sub_r);

        let (det_l, det_r) = match self.config.stereo_link_mode {
            StereoLinkMode::LinkedMax => {
                let linked = max_f64(tp_l, tp_r);
                (linked, linked)
            }
            StereoLinkMode::Unlinked => (tp_l, tp_r),
            StereoLinkMode::WeightedLink => {
                let linked = max_f64(tp_l, tp_r);
                let w = self.config.stereo_link_amount;
                (tp_l * (1.0 - w) + linked * w, tp_r * (1.0 - w) + linked * w)
            }
        };

        let env_l = self.envelope_left.process(det_l);
        let env_r = self.envelope_right.process(det_r);

        let gain_l = compute_brickwall_gain(env_l, self.effective_ceiling_linear);
        let gain_r = compute_brickwall_gain(env_r, self.effective_ceiling_linear);

        let delayed_l = self.delay_left.push_pop(driven_l) as f64;
        let delayed_r = self.delay_right.push_pop(driven_r) as f64;

        let raw_out_l = delayed_l * gain_l;
        let raw_out_r = delayed_r * gain_r;

        let (out_l, clipped_l) = self.finalize_channel_output(raw_out_l);
        let (out_r, clipped_r) = self.finalize_channel_output(raw_out_r);

        if clipped_l || clipped_r {
            self.telemetry.hard_clip_interventions =
                self.telemetry.hard_clip_interventions.saturating_add(1);
        }

        let input_sample_peak = max_f64(sample_peak_l, sample_peak_r);
        let input_true_peak = max_f64(tp_l, tp_r);
        let input_true_peak_dbtp = linear_to_dbtp(input_true_peak);
        let min_gain = min_f64(gain_l, gain_r);
        let gain_reduction_db = if min_gain < 1.0 {
            let gr = -linear_to_dbtp(min_gain);
            if gr.is_finite() && gr > 0.0 { gr } else { 0.0 }
        } else {
            0.0
        };
        let is_limiting = gain_reduction_db > 1.0e-6;
        let isp_exceeded = input_true_peak > input_sample_peak + 1.0e-6;
        let output_peak_linear = max_f64((out_l as f64).abs(), (out_r as f64).abs());

        self.last_metrics = LimiterFrameMetrics {
            input_sample_peak_linear: input_sample_peak,
            input_true_peak_linear: input_true_peak,
            input_true_peak_dbtp,
            output_peak_linear,
            gain_reduction_db,
            applied_gain_left: gain_l,
            applied_gain_right: gain_r,
            is_limiting,
            isp_exceeded_sample_peak: isp_exceeded,
        };

        self.telemetry.frames_processed = self.telemetry.frames_processed.saturating_add(1);
        if is_limiting {
            self.telemetry.limiting_frames = self.telemetry.limiting_frames.saturating_add(1);
        }
        if isp_exceeded {
            self.telemetry.isp_frames_detected =
                self.telemetry.isp_frames_detected.saturating_add(1);
        }
        if input_true_peak_dbtp > self.telemetry.max_input_true_peak_dbtp {
            self.telemetry.max_input_true_peak_dbtp = input_true_peak_dbtp;
        }
        if gain_reduction_db > self.telemetry.max_gain_reduction_db {
            self.telemetry.max_gain_reduction_db = gain_reduction_db;
        }

        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), TruePeakLimiterError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(TruePeakLimiterError::BlockLengthMismatch);
        }
        let mut idx = 0usize;
        while idx < len {
            let (l, r) = self.process_stereo_sample(in_left[idx], in_right[idx]);
            out_left[idx] = l;
            out_right[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    fn finalize_channel_output(&self, value: f64) -> (f32, bool) {
        if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
            return (0.0, false);
        }
        let mut clipped = false;
        let bounded = if self.config.enable_hard_safety_clip {
            if value > self.ceiling_linear {
                clipped = true;
                self.ceiling_linear
            } else if value < -self.ceiling_linear {
                clipped = true;
                -self.ceiling_linear
            } else {
                value
            }
        } else {
            value
        };
        let out = bounded as f32;
        if out.is_finite() {
            (out, clipped)
        } else {
            (0.0, clipped)
        }
    }
}

pub fn linear_to_dbtp(linear: f64) -> f64 {
    if !linear.is_finite() {
        return SILENCE_FLOOR_DBTP;
    }
    let abs_val = linear.abs();
    if abs_val <= SILENCE_FLOOR_LINEAR {
        return SILENCE_FLOOR_DBTP;
    }
    let db = 20.0 * log10_f64(abs_val);
    if !db.is_finite() || db < SILENCE_FLOOR_DBTP {
        SILENCE_FLOOR_DBTP
    } else {
        db
    }
}

pub fn dbtp_to_linear(dbtp: f64) -> f64 {
    db_to_linear(dbtp)
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= SILENCE_FLOOR_DBTP {
        return 0.0;
    }
    let clamped = if db > 120.0 { 120.0 } else { db };
    pow10_f64(clamped * 0.05)
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), TruePeakLimiterError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(TruePeakLimiterError::InvalidSampleRate);
    }
    Ok(())
}

fn compute_effective_hold_samples(config: &TruePeakLimiterConfig) -> usize {
    let configured_hold =
        round_non_negative_f64_to_usize((config.hold_ms * 0.001) * config.sample_rate_hz);
    if configured_hold > config.lookahead_samples {
        configured_hold
    } else {
        config.lookahead_samples
    }
}

fn compute_brickwall_gain(envelope_linear: f64, effective_ceiling_linear: f64) -> f64 {
    if !envelope_linear.is_finite()
        || envelope_linear <= effective_ceiling_linear
        || envelope_linear <= DENORMAL_THRESHOLD
    {
        return 1.0;
    }
    let gain = effective_ceiling_linear / envelope_linear;
    if !gain.is_finite() || gain <= 0.0 {
        0.0
    } else if gain > 1.0 {
        1.0
    } else {
        gain
    }
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if !time_ms.is_finite() || time_ms <= 0.0 {
        return 0.0;
    }
    let tau_samples = (time_ms * 0.001) * sample_rate_hz;
    if !tau_samples.is_finite() || tau_samples <= 0.0 {
        return 0.0;
    }
    let coeff = exp_f64(-1.0 / tau_samples);
    if !coeff.is_finite() || coeff < 0.0 {
        0.0
    } else if coeff >= 1.0 {
        1.0 - 1.0e-12
    } else {
        coeff
    }
}

fn sanitize_sample_f32(sample: f32, sanitized_count: &mut u64) -> f32 {
    if !sample.is_finite() {
        *sanitized_count = sanitized_count.saturating_add(1);
        return 0.0;
    }
    let abs_val = (sample as f64).abs();
    if abs_val < DENORMAL_THRESHOLD {
        return 0.0;
    }
    if abs_val > MAX_SAFE_INPUT_AMPLITUDE {
        *sanitized_count = sanitized_count.saturating_add(1);
        if sample.is_sign_negative() {
            return -(MAX_SAFE_INPUT_AMPLITUDE as f32);
        }
        return MAX_SAFE_INPUT_AMPLITUDE as f32;
    }
    sample
}

fn sanitize_sample_f64(sample: f64, sanitized_count: &mut u64) -> f64 {
    if !sample.is_finite() {
        *sanitized_count = sanitized_count.saturating_add(1);
        return 0.0;
    }
    let abs_val = sample.abs();
    if abs_val < DENORMAL_THRESHOLD {
        return 0.0;
    }
    if abs_val > MAX_SAFE_INPUT_AMPLITUDE {
        *sanitized_count = sanitized_count.saturating_add(1);
        if sample.is_sign_negative() {
            return -MAX_SAFE_INPUT_AMPLITUDE;
        }
        return MAX_SAFE_INPUT_AMPLITUDE;
    }
    sample
}

fn clamp_safe_f32(value: f64) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        return 0.0;
    }
    let bounded = if value > MAX_SAFE_INPUT_AMPLITUDE {
        MAX_SAFE_INPUT_AMPLITUDE
    } else if value < -MAX_SAFE_INPUT_AMPLITUDE {
        -MAX_SAFE_INPUT_AMPLITUDE
    } else {
        value
    };
    let out = bounded as f32;
    if out.is_finite() { out } else { 0.0 }
}

fn max_abs_4(values: &[f64; OVERSAMPLING_FACTOR]) -> f64 {
    let mut peak = 0.0;
    let mut idx = 0usize;
    while idx < OVERSAMPLING_FACTOR {
        let mag = values[idx].abs();
        if mag > peak {
            peak = mag;
        }
        idx += 1;
    }
    peak
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a <= b { a } else { b }
}

fn round_non_negative_f64_to_usize(value: f64) -> usize {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    let max_limit = 1_000_000.0;
    if value >= max_limit {
        return max_limit as usize;
    }
    (value + 0.5) as usize
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x < -708.0 {
        return 0.0;
    }
    if x > 709.0 {
        return f64::MAX;
    }
    let k_float = x / LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i64
    } else {
        (k_float - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1u32;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    scale_pow2_f64(sum, k)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    let mut exp = raw_exp - 1023;
    let mut mantissa = if raw_exp == 0 {
        let scaled = x * scale_pow2_f64(1.0, 54);
        let sbits = scaled.to_bits();
        exp = (((sbits >> 52) & 0x7ff) as i64) - 1023 - 54;
        f64::from_bits((1023u64 << 52) | (sbits & 0x000f_ffff_ffff_ffff))
    } else {
        f64::from_bits((1023u64 << 52) | (bits & 0x000f_ffff_ffff_ffff))
    };

    if mantissa > SQRT_2 {
        mantissa *= 0.5;
        exp += 1;
    }
    let t = (mantissa - 1.0) / (mantissa + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = 0.0;
    let mut k = 0u32;
    while k < 10 {
        let denom = (2 * k + 1) as f64;
        sum += power / denom;
        power *= t2;
        k += 1;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * LOG10_E
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn scale_pow2_f64(mut value: f64, mut exp: i64) -> f64 {
    while exp > 1023 {
        value *= f64::from_bits(2046u64 << 52);
        exp -= 1023;
    }
    while exp < -1022 {
        value *= f64::from_bits(1u64 << 52);
        exp += 1022;
    }
    let factor = f64::from_bits(((exp + 1023) as u64) << 52);
    value * factor
}

#[cfg(test)]
mod tests;
