#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN2_F64: f64 = core::f64::consts::LN_2;
const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MIN_HPF_HZ: f32 = 10.0;
const MAX_HPF_HZ: f32 = 200.0;
const MIN_LPF_HZ: f32 = 120.0;
const MAX_LPF_HZ: f32 = 2_500.0;
const MIN_SCHMITT: f32 = 0.000_01;
const MAX_SCHMITT: f32 = 0.25;
const MIN_PERIOD_SAMPLES: u32 = 4;
const MAX_PERIOD_SAMPLES: u32 = 4_096;
const MIN_ATTACK_MS: f32 = 0.1;
const MAX_ATTACK_MS: f32 = 200.0;
const MIN_RELEASE_MS: f32 = 1.0;
const MAX_RELEASE_MS: f32 = 2_000.0;
const MAX_GATE_THRESHOLD: f32 = 0.1;
const MIN_SUB_LPF_HZ: f32 = 40.0;
const MAX_SUB_LPF_HZ: f32 = 2_000.0;
const MIN_SUB_LPF_Q: f32 = 0.3;
const MAX_SUB_LPF_Q: f32 = 4.0;
const MAX_MIX_GAIN: f32 = 2.0;
const MIN_OUTPUT_LIMIT: f32 = 0.25;
const MAX_OUTPUT_LIMIT: f32 = 2.0;
const MAX_TRACK_STALE_FACTOR: f32 = 2.5;
const TRIANGLE_LEAK: f32 = 0.996;
const PULSE_SLEW_ALPHA: f32 = 0.18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubOctaveError {
    InvalidSampleRate,
    InvalidTrackingFilterRange,
    InvalidSchmittThreshold,
    InvalidMinTriggerPeriod,
    InvalidEnvelopeTimes,
    InvalidGateThreshold,
    InvalidSubLpfConfig,
    InvalidMixGain,
    InvalidOutputLimit,
    BufferLengthMismatch,
}

impl fmt::Display for SubOctaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 Hz 之间且为有限值",
            Self::InvalidTrackingFilterRange => {
                "检测预滤波频段无效，需满足高通小于低通且在合法范围内"
            }
            Self::InvalidSchmittThreshold => "施密特触发迟滞阈值无效，必须在 0.00001 至 0.25 之间",
            Self::InvalidMinTriggerPeriod => "最小触发防抖周期无效，必须在 4 至 4096 采样之间",
            Self::InvalidEnvelopeTimes => {
                "包络跟随起音或释放时间无效，必须为正有限值且在合法范围内"
            }
            Self::InvalidGateThreshold => "噪声门阈值无效，必须在 0.0 至 0.1 之间",
            Self::InvalidSubLpfConfig => {
                "低八度整形低通参数无效，截止频率须低于奈奎斯特且 Q 值合法"
            }
            Self::InvalidMixGain => "干湿或分频混音增益无效，必须在 0.0 至 2.0 之间",
            Self::InvalidOutputLimit => "输出软限幅上限无效，必须在 0.25 至 2.0 之间",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        };
        f.write_str(msg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubWaveformMode {
    Square,
    BlendPulse,
    SmoothTriangle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackerPolarityMode {
    RisingEdge,
    FallingEdge,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubOctaveConfig {
    pub sample_rate_hz: f32,
    pub tracking_hpf_hz: f32,
    pub tracking_lpf_hz: f32,
    pub schmitt_threshold: f32,
    pub min_trigger_period_samples: u32,
    pub env_attack_ms: f32,
    pub env_release_ms: f32,
    pub env_gate_threshold: f32,
    pub sub_lpf_cutoff_hz: f32,
    pub sub_lpf_q: f32,
    pub dry_gain: f32,
    pub oct1_gain: f32,
    pub oct2_gain: f32,
    pub waveform_mode: SubWaveformMode,
    pub tracker_mode: TrackerPolarityMode,
    pub stereo_link: bool,
    pub output_limit: f32,
}

impl SubOctaveConfig {
    pub fn standard(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            tracking_hpf_hz: 38.0,
            tracking_lpf_hz: 620.0,
            schmitt_threshold: 0.008,
            min_trigger_period_samples: 24,
            env_attack_ms: 2.5,
            env_release_ms: 48.0,
            env_gate_threshold: 0.003,
            sub_lpf_cutoff_hz: 240.0,
            sub_lpf_q: 0.707,
            dry_gain: 0.85,
            oct1_gain: 0.55,
            oct2_gain: 0.25,
            waveform_mode: SubWaveformMode::BlendPulse,
            tracker_mode: TrackerPolarityMode::RisingEdge,
            stereo_link: true,
            output_limit: 1.0,
        }
    }

    pub fn preset_bass_thickener(sample_rate_hz: f32) -> Self {
        Self {
            tracking_hpf_hz: 32.0,
            tracking_lpf_hz: 420.0,
            schmitt_threshold: 0.01,
            min_trigger_period_samples: 36,
            env_attack_ms: 3.0,
            env_release_ms: 65.0,
            env_gate_threshold: 0.004,
            sub_lpf_cutoff_hz: 160.0,
            sub_lpf_q: 0.8,
            dry_gain: 0.9,
            oct1_gain: 0.65,
            oct2_gain: 0.15,
            waveform_mode: SubWaveformMode::SmoothTriangle,
            ..Self::standard(sample_rate_hz)
        }
    }

    pub fn preset_synth_sub_drop(sample_rate_hz: f32) -> Self {
        Self {
            tracking_hpf_hz: 28.0,
            tracking_lpf_hz: 520.0,
            schmitt_threshold: 0.005,
            min_trigger_period_samples: 28,
            env_attack_ms: 1.2,
            env_release_ms: 90.0,
            env_gate_threshold: 0.002,
            sub_lpf_cutoff_hz: 190.0,
            sub_lpf_q: 1.15,
            dry_gain: 0.25,
            oct1_gain: 0.8,
            oct2_gain: 0.65,
            waveform_mode: SubWaveformMode::Square,
            ..Self::standard(sample_rate_hz)
        }
    }

    pub fn preset_guitar_octave_down(sample_rate_hz: f32) -> Self {
        Self {
            tracking_hpf_hz: 65.0,
            tracking_lpf_hz: 900.0,
            schmitt_threshold: 0.007,
            min_trigger_period_samples: 18,
            env_attack_ms: 2.0,
            env_release_ms: 42.0,
            env_gate_threshold: 0.003,
            sub_lpf_cutoff_hz: 360.0,
            sub_lpf_q: 0.72,
            dry_gain: 0.95,
            oct1_gain: 0.6,
            oct2_gain: 0.2,
            waveform_mode: SubWaveformMode::BlendPulse,
            ..Self::standard(sample_rate_hz)
        }
    }

    pub fn validate(&self) -> Result<(), SubOctaveError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE
            || self.sample_rate_hz > MAX_SAMPLE_RATE
        {
            return Err(SubOctaveError::InvalidSampleRate);
        }
        if !self.tracking_hpf_hz.is_finite()
            || !self.tracking_lpf_hz.is_finite()
            || self.tracking_hpf_hz < MIN_HPF_HZ
            || self.tracking_hpf_hz > MAX_HPF_HZ
            || self.tracking_lpf_hz < MIN_LPF_HZ
            || self.tracking_lpf_hz > MAX_LPF_HZ
            || self.tracking_hpf_hz >= self.tracking_lpf_hz
            || self.tracking_lpf_hz >= self.sample_rate_hz * 0.45
        {
            return Err(SubOctaveError::InvalidTrackingFilterRange);
        }
        if !self.schmitt_threshold.is_finite()
            || self.schmitt_threshold < MIN_SCHMITT
            || self.schmitt_threshold > MAX_SCHMITT
        {
            return Err(SubOctaveError::InvalidSchmittThreshold);
        }
        if self.min_trigger_period_samples < MIN_PERIOD_SAMPLES
            || self.min_trigger_period_samples > MAX_PERIOD_SAMPLES
        {
            return Err(SubOctaveError::InvalidMinTriggerPeriod);
        }
        if !self.env_attack_ms.is_finite()
            || !self.env_release_ms.is_finite()
            || self.env_attack_ms < MIN_ATTACK_MS
            || self.env_attack_ms > MAX_ATTACK_MS
            || self.env_release_ms < MIN_RELEASE_MS
            || self.env_release_ms > MAX_RELEASE_MS
        {
            return Err(SubOctaveError::InvalidEnvelopeTimes);
        }
        if !self.env_gate_threshold.is_finite()
            || self.env_gate_threshold < 0.0
            || self.env_gate_threshold > MAX_GATE_THRESHOLD
        {
            return Err(SubOctaveError::InvalidGateThreshold);
        }
        if !self.sub_lpf_cutoff_hz.is_finite()
            || !self.sub_lpf_q.is_finite()
            || self.sub_lpf_cutoff_hz < MIN_SUB_LPF_HZ
            || self.sub_lpf_cutoff_hz > MAX_SUB_LPF_HZ
            || self.sub_lpf_cutoff_hz >= self.sample_rate_hz * 0.45
            || self.sub_lpf_q < MIN_SUB_LPF_Q
            || self.sub_lpf_q > MAX_SUB_LPF_Q
        {
            return Err(SubOctaveError::InvalidSubLpfConfig);
        }
        if !self.dry_gain.is_finite()
            || !self.oct1_gain.is_finite()
            || !self.oct2_gain.is_finite()
            || self.dry_gain < 0.0
            || self.dry_gain > MAX_MIX_GAIN
            || self.oct1_gain < 0.0
            || self.oct1_gain > MAX_MIX_GAIN
            || self.oct2_gain < 0.0
            || self.oct2_gain > MAX_MIX_GAIN
        {
            return Err(SubOctaveError::InvalidMixGain);
        }
        if !self.output_limit.is_finite()
            || self.output_limit < MIN_OUTPUT_LIMIT
            || self.output_limit > MAX_OUTPUT_LIMIT
        {
            return Err(SubOctaveError::InvalidOutputLimit);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SubOctaveTelemetry {
    pub input_peak: f32,
    pub sub_peak: f32,
    pub output_peak: f32,
    pub current_envelope: f32,
    pub estimated_input_hz: f32,
    pub tracking_confidence: f32,
    pub trigger_count: u64,
    pub gate_open: bool,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHpf {
    coeff: f32,
    prev_in: f32,
    prev_out: f32,
}

impl OnePoleHpf {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let coeff = Self::compute_coeff(cutoff_hz, sample_rate_hz);
        Self {
            coeff,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn compute_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
        let w = -TAU_F64 * (cutoff_hz as f64) / (sample_rate_hz as f64);
        exp_f64(w).clamp(0.0, 0.999_99) as f32
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        self.coeff = Self::compute_coeff(cutoff_hz, sample_rate_hz);
    }

    fn process(&mut self, input: f32) -> f32 {
        let out = self.coeff * (self.prev_out + input - self.prev_in);
        self.prev_in = input;
        self.prev_out = if out.is_finite() { out } else { 0.0 };
        self.prev_out
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadLpf {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadLpf {
    fn new(cutoff_hz: f32, q: f32, sample_rate_hz: f32) -> Self {
        let mut filter = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        filter.set_params(cutoff_hz, q, sample_rate_hz);
        filter
    }

    fn set_params(&mut self, cutoff_hz: f32, q: f32, sample_rate_hz: f32) {
        let clamped_hz = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        let omega = TAU_F64 * (clamped_hz as f64) / (sample_rate_hz as f64);
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * (q.max(0.2) as f64));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b1 = 1.0 - cos_w;
        self.b0 = (0.5 * b1 * inv_a0) as f32;
        self.b1 = (b1 * inv_a0) as f32;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w * inv_a0) as f32;
        self.a2 = ((1.0 - alpha) * inv_a0) as f32;
    }

    fn process(&mut self, input: f32) -> f32 {
        let out = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * out + self.z2;
        let next_z2 = self.b2 * input - self.a2 * out;
        if out.is_finite() && next_z1.is_finite() && next_z2.is_finite() {
            self.z1 = next_z1;
            self.z2 = next_z2;
            out
        } else {
            self.z1 = 0.0;
            self.z2 = 0.0;
            0.0
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeFollower {
    attack_coeff: f32,
    release_coeff: f32,
    value: f32,
}

impl EnvelopeFollower {
    fn new(attack_ms: f32, release_ms: f32, sample_rate_hz: f32) -> Self {
        let mut follower = Self {
            attack_coeff: 0.0,
            release_coeff: 0.0,
            value: 0.0,
        };
        follower.set_times(attack_ms, release_ms, sample_rate_hz);
        follower
    }

    fn compute_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
        let tau_samples = (time_ms as f64) * 0.001 * (sample_rate_hz as f64);
        if tau_samples <= 0.0 {
            0.0
        } else {
            exp_f64(-1.0 / tau_samples).clamp(0.0, 0.999_999) as f32
        }
    }

    fn set_times(&mut self, attack_ms: f32, release_ms: f32, sample_rate_hz: f32) {
        self.attack_coeff = Self::compute_coeff(attack_ms, sample_rate_hz);
        self.release_coeff = Self::compute_coeff(release_ms, sample_rate_hz);
    }

    fn process(&mut self, abs_sample: f32) -> f32 {
        let coeff = if abs_sample > self.value {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.value = abs_sample + coeff * (self.value - abs_sample);
        if !self.value.is_finite() || self.value < 0.0 {
            self.value = 0.0;
        }
        self.value
    }

    fn reset(&mut self) {
        self.value = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct DividerChannelState {
    track_hpf: OnePoleHpf,
    track_lpf: BiquadLpf,
    sub_lpf: BiquadLpf,
    envelope: EnvelopeFollower,
    positive_arm: bool,
    samples_since_trigger: u32,
    last_period_samples: f32,
    oct1_sign: f32,
    oct2_sign: f32,
    oct1_smooth: f32,
    oct2_smooth: f32,
    oct1_tri: f32,
    oct2_tri: f32,
    confidence: f32,
    trigger_count: u64,
}

impl DividerChannelState {
    fn new(config: &SubOctaveConfig) -> Self {
        Self {
            track_hpf: OnePoleHpf::new(config.tracking_hpf_hz, config.sample_rate_hz),
            track_lpf: BiquadLpf::new(config.tracking_lpf_hz, 0.707, config.sample_rate_hz),
            sub_lpf: BiquadLpf::new(
                config.sub_lpf_cutoff_hz,
                config.sub_lpf_q,
                config.sample_rate_hz,
            ),
            envelope: EnvelopeFollower::new(
                config.env_attack_ms,
                config.env_release_ms,
                config.sample_rate_hz,
            ),
            positive_arm: false,
            samples_since_trigger: 0,
            last_period_samples: 0.0,
            oct1_sign: 1.0,
            oct2_sign: 1.0,
            oct1_smooth: 0.0,
            oct2_smooth: 0.0,
            oct1_tri: 0.0,
            oct2_tri: 0.0,
            confidence: 0.0,
            trigger_count: 0,
        }
    }

    fn apply_config(&mut self, config: &SubOctaveConfig) {
        self.track_hpf
            .set_cutoff(config.tracking_hpf_hz, config.sample_rate_hz);
        self.track_lpf
            .set_params(config.tracking_lpf_hz, 0.707, config.sample_rate_hz);
        self.sub_lpf.set_params(
            config.sub_lpf_cutoff_hz,
            config.sub_lpf_q,
            config.sample_rate_hz,
        );
        self.envelope.set_times(
            config.env_attack_ms,
            config.env_release_ms,
            config.sample_rate_hz,
        );
    }

    fn reset(&mut self) {
        self.track_hpf.reset();
        self.track_lpf.reset();
        self.sub_lpf.reset();
        self.envelope.reset();
        self.positive_arm = false;
        self.samples_since_trigger = 0;
        self.last_period_samples = 0.0;
        self.oct1_sign = 1.0;
        self.oct2_sign = 1.0;
        self.oct1_smooth = 0.0;
        self.oct2_smooth = 0.0;
        self.oct1_tri = 0.0;
        self.oct2_tri = 0.0;
        self.confidence = 0.0;
        self.trigger_count = 0;
    }

    fn step_tracker(&mut self, track_input: f32, config: &SubOctaveConfig) {
        let hp = self.track_hpf.process(track_input);
        let filtered = self.track_lpf.process(hp);
        self.samples_since_trigger = self.samples_since_trigger.saturating_add(1);

        let threshold = config.schmitt_threshold;
        let triggered = match config.tracker_mode {
            TrackerPolarityMode::RisingEdge => {
                if !self.positive_arm && filtered >= threshold {
                    self.positive_arm = true;
                    self.samples_since_trigger >= config.min_trigger_period_samples
                } else {
                    if self.positive_arm && filtered <= -threshold {
                        self.positive_arm = false;
                    }
                    false
                }
            }
            TrackerPolarityMode::FallingEdge => {
                if !self.positive_arm && filtered <= -threshold {
                    self.positive_arm = true;
                    self.samples_since_trigger >= config.min_trigger_period_samples
                } else {
                    if self.positive_arm && filtered >= threshold {
                        self.positive_arm = false;
                    }
                    false
                }
            }
        };

        if triggered {
            let period = self.samples_since_trigger as f32;
            self.last_period_samples = if self.last_period_samples > 0.0 {
                0.7 * self.last_period_samples + 0.3 * period
            } else {
                period
            };
            self.samples_since_trigger = 0;
            self.trigger_count = self.trigger_count.saturating_add(1);
            self.confidence = (self.confidence + 0.35).min(1.0);
            self.oct1_sign = -self.oct1_sign;
            if self.oct1_sign > 0.0 {
                self.oct2_sign = -self.oct2_sign;
            }
        } else if self.last_period_samples > 0.0
            && (self.samples_since_trigger as f32)
                > self.last_period_samples * MAX_TRACK_STALE_FACTOR
        {
            self.confidence *= 0.995;
            if self.confidence < 0.001 {
                self.confidence = 0.0;
                self.last_period_samples = 0.0;
            }
        }
    }

    fn render_sub_voice(&mut self, config: &SubOctaveConfig) -> f32 {
        let tri_step1 = if self.last_period_samples > 0.0 {
            (2.0 / self.last_period_samples).clamp(0.0005, 0.25)
        } else {
            0.01
        };
        let tri_step2 = tri_step1 * 0.5;

        self.oct1_smooth += PULSE_SLEW_ALPHA * (self.oct1_sign - self.oct1_smooth);
        self.oct2_smooth += PULSE_SLEW_ALPHA * (self.oct2_sign - self.oct2_smooth);

        self.oct1_tri =
            (self.oct1_tri * TRIANGLE_LEAK + self.oct1_sign * tri_step1).clamp(-1.0, 1.0);
        self.oct2_tri =
            (self.oct2_tri * TRIANGLE_LEAK + self.oct2_sign * tri_step2).clamp(-1.0, 1.0);

        let (v1, v2) = match config.waveform_mode {
            SubWaveformMode::Square => (self.oct1_sign, self.oct2_sign),
            SubWaveformMode::BlendPulse => (
                0.55 * self.oct1_sign + 0.45 * self.oct1_smooth,
                0.55 * self.oct2_sign + 0.45 * self.oct2_smooth,
            ),
            SubWaveformMode::SmoothTriangle => (self.oct1_tri, self.oct2_tri),
        };

        config.oct1_gain * v1 + config.oct2_gain * v2
    }

    fn shape_output(
        &mut self,
        dry: f32,
        raw_sub: f32,
        env: f32,
        config: &SubOctaveConfig,
    ) -> (f32, f32) {
        let gate_gain = compute_gate_gain(env, config.env_gate_threshold);
        let gated_sub = raw_sub * env * gate_gain;
        let shaped_sub = self.sub_lpf.process(gated_sub);
        let mixed = dry * config.dry_gain + shaped_sub;
        let limited = soft_clip(mixed, config.output_limit);
        (shaped_sub, limited)
    }

    fn estimated_hz(&self, sample_rate_hz: f32) -> f32 {
        if self.last_period_samples > 0.0 && self.confidence > 0.05 {
            sample_rate_hz / self.last_period_samples
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone)]
pub struct SubOctaveDividerTracker {
    config: SubOctaveConfig,
    left: DividerChannelState,
    right: DividerChannelState,
    telemetry: SubOctaveTelemetry,
}

impl SubOctaveDividerTracker {
    pub fn new(config: SubOctaveConfig) -> Result<Self, SubOctaveError> {
        config.validate()?;
        Ok(Self {
            left: DividerChannelState::new(&config),
            right: DividerChannelState::new(&config),
            telemetry: SubOctaveTelemetry::default(),
            config,
        })
    }

    pub fn config(&self) -> SubOctaveConfig {
        self.config
    }

    pub fn telemetry(&self) -> SubOctaveTelemetry {
        self.telemetry
    }

    pub fn update_config(&mut self, config: SubOctaveConfig) -> Result<(), SubOctaveError> {
        config.validate()?;
        self.config = config;
        self.left.apply_config(&self.config);
        self.right.apply_config(&self.config);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.telemetry = SubOctaveTelemetry::default();
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input);
        self.left.step_tracker(dry, &self.config);
        let env = self.left.envelope.process(dry.abs());
        let raw_sub = self.left.render_sub_voice(&self.config);
        let (shaped_sub, out) = self.left.shape_output(dry, raw_sub, env, &self.config);

        self.telemetry.input_peak = self.telemetry.input_peak.max(dry.abs());
        self.telemetry.sub_peak = self.telemetry.sub_peak.max(shaped_sub.abs());
        self.telemetry.output_peak = self.telemetry.output_peak.max(out.abs());
        self.telemetry.current_envelope = env;
        self.telemetry.estimated_input_hz = self.left.estimated_hz(self.config.sample_rate_hz);
        self.telemetry.tracking_confidence = self.left.confidence;
        self.telemetry.trigger_count = self.left.trigger_count;
        self.telemetry.gate_open = env > self.config.env_gate_threshold;
        out
    }

    pub fn process_mono_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), SubOctaveError> {
        if input.len() != output.len() {
            return Err(SubOctaveError::BufferLengthMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_mono_sample(*src);
        }
        Ok(())
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_mono_sample(*sample);
        }
    }

    pub fn process_stereo_sample(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left_in);
        let dry_r = sanitize_sample(right_in);

        let (sub_l, sub_r, env_l, env_r) = if self.config.stereo_link {
            let mono_track = 0.5 * (dry_l + dry_r);
            self.left.step_tracker(mono_track, &self.config);
            let linked_env = self.left.envelope.process(dry_l.abs().max(dry_r.abs()));
            let raw_sub = self.left.render_sub_voice(&self.config);
            let (sl, ol) = self
                .left
                .shape_output(dry_l, raw_sub, linked_env, &self.config);
            let (sr, or) = self
                .right
                .shape_output(dry_r, raw_sub, linked_env, &self.config);
            self.telemetry.input_peak = self.telemetry.input_peak.max(dry_l.abs().max(dry_r.abs()));
            self.telemetry.sub_peak = self.telemetry.sub_peak.max(sl.abs().max(sr.abs()));
            self.telemetry.output_peak = self.telemetry.output_peak.max(ol.abs().max(or.abs()));
            self.telemetry.current_envelope = linked_env;
            self.telemetry.estimated_input_hz = self.left.estimated_hz(self.config.sample_rate_hz);
            self.telemetry.tracking_confidence = self.left.confidence;
            self.telemetry.trigger_count = self.left.trigger_count;
            self.telemetry.gate_open = linked_env > self.config.env_gate_threshold;
            return (ol, or);
        } else {
            self.left.step_tracker(dry_l, &self.config);
            self.right.step_tracker(dry_r, &self.config);
            let el = self.left.envelope.process(dry_l.abs());
            let er = self.right.envelope.process(dry_r.abs());
            let rl = self.left.render_sub_voice(&self.config);
            let rr = self.right.render_sub_voice(&self.config);
            (rl, rr, el, er)
        };

        let (sl, ol) = self.left.shape_output(dry_l, sub_l, env_l, &self.config);
        let (sr, or) = self.right.shape_output(dry_r, sub_r, env_r, &self.config);
        let max_env = env_l.max(env_r);
        self.telemetry.input_peak = self.telemetry.input_peak.max(dry_l.abs().max(dry_r.abs()));
        self.telemetry.sub_peak = self.telemetry.sub_peak.max(sl.abs().max(sr.abs()));
        self.telemetry.output_peak = self.telemetry.output_peak.max(ol.abs().max(or.abs()));
        self.telemetry.current_envelope = max_env;
        self.telemetry.estimated_input_hz = 0.5
            * (self.left.estimated_hz(self.config.sample_rate_hz)
                + self.right.estimated_hz(self.config.sample_rate_hz));
        self.telemetry.tracking_confidence = self.left.confidence.max(self.right.confidence);
        self.telemetry.trigger_count = self.left.trigger_count + self.right.trigger_count;
        self.telemetry.gate_open = max_env > self.config.env_gate_threshold;
        (ol, or)
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), SubOctaveError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(SubOctaveError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (l, r) = self.process_stereo_sample(left_in[i], right_in[i]);
            left_out[i] = l;
            right_out[i] = r;
        }
        Ok(())
    }
}

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn compute_gate_gain(env: f32, threshold: f32) -> f32 {
    if threshold <= 0.0 || env >= threshold * 2.0 {
        return 1.0;
    }
    if env <= threshold * 0.5 {
        return 0.0;
    }
    let norm = (env - threshold * 0.5) / (threshold * 1.5);
    norm * norm * (3.0 - 2.0 * norm)
}

fn soft_clip(x: f32, limit: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let scaled = x / limit;
    let abs_s = scaled.abs();
    if abs_s <= 1.0 {
        let s2 = scaled * scaled;
        let t = scaled * (27.0 + s2) / (27.0 + 9.0 * s2);
        return t * limit;
    }
    if scaled > 0.0 { limit } else { -limit }
}

fn exp_f64(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::INFINITY;
    }
    let k_float = x / LN2_F64;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i32
    } else {
        (k_float - 0.5) as i32
    };
    let r = x - (k as f64) * LN2_F64;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r2 * r * (1.0 / 6.0)
        + r2 * r2 * (1.0 / 24.0)
        + r2 * r2 * r * (1.0 / 120.0)
        + r2 * r2 * r2 * (1.0 / 720.0)
        + r2 * r2 * r2 * r * (1.0 / 5040.0);
    scale_pow2(poly, k)
}

fn scale_pow2(mut value: f64, exp: i32) -> f64 {
    if exp >= 0 {
        let mut remaining = exp;
        while remaining > 0 {
            value *= 2.0;
            remaining -= 1;
        }
    } else {
        let mut remaining = -exp;
        while remaining > 0 {
            value *= 0.5;
            remaining -= 1;
        }
    }
    value
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut reduced = angle % TAU_F64;
    if reduced > PI_F64 {
        reduced -= TAU_F64;
    } else if reduced < -PI_F64 {
        reduced += TAU_F64;
    }
    let half_pi = 0.5 * PI_F64;
    let (quad_angle, flip_cos) = if reduced > half_pi {
        (PI_F64 - reduced, true)
    } else if reduced < -half_pi {
        (-PI_F64 - reduced, true)
    } else {
        (reduced, false)
    };
    let x = quad_angle;
    let x2 = x * x;
    let mut sin_term = x;
    let mut sin_sum = x;
    let mut cos_term = 1.0;
    let mut cos_sum = 1.0;
    let mut k = 1u32;
    while k <= 10 {
        let d_sin = ((2 * k) * (2 * k + 1)) as f64;
        sin_term *= -x2 / d_sin;
        sin_sum += sin_term;
        let d_cos = ((2 * k - 1) * (2 * k)) as f64;
        cos_term *= -x2 / d_cos;
        cos_sum += cos_term;
        k += 1;
    }
    let cos_val = if flip_cos { -cos_sum } else { cos_sum };
    (sin_sum, cos_val)
}

#[cfg(test)]
mod tests;
