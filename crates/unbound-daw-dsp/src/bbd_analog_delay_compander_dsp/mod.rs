#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MAX_BBD_STAGES: usize = 4096;
const MAX_CLOCK_STEPS_PER_SAMPLE: usize = 32;
const PI_F32: f32 = core::f32::consts::PI;
const TAU_F32: f32 = core::f32::consts::TAU;
const HALF_PI_F32: f32 = core::f32::consts::FRAC_PI_2;
const DENORMAL_FLOOR_F32: f32 = 1.0e-30;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_DELAY_TIME_MS: f32 = 1.0;
const MAX_DELAY_TIME_MS: f32 = 2_000.0;
const MIN_SMOOTHING_MS: f32 = 0.5;
const MAX_SMOOTHING_MS: f32 = 500.0;
const MAX_FEEDBACK: f32 = 1.15;
const MAX_LFO_RATE_HZ: f32 = 12.0;
const MAX_LFO_DEPTH_MS: f32 = 20.0;
const MIN_ATTACK_MS: f32 = 0.2;
const MAX_ATTACK_MS: f32 = 200.0;
const MIN_RELEASE_MS: f32 = 5.0;
const MAX_RELEASE_MS: f32 = 1_000.0;
const MAX_NOISE_FLOOR: f32 = 0.1;
const MIN_ANTI_ALIAS_SCALE: f32 = 0.1;
const MAX_ANTI_ALIAS_SCALE: f32 = 0.95;
const MIN_DRIVE: f32 = 0.1;
const MAX_DRIVE: f32 = 8.0;
const MIN_LEAKAGE_HZ: f32 = 500.0;
const MAX_LEAKAGE_HZ: f32 = 20_000.0;
const MIN_CHARGE_RETENTION: f32 = 0.85;
const MAX_CLOCK_BLEED: f32 = 0.02;
const BUTTERWORTH_Q: f32 = core::f32::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdDelayError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidDelayTime,
    InvalidSmoothingTime,
    InvalidFeedback,
    InvalidMix,
    InvalidLfoRate,
    InvalidLfoDepth,
    InvalidCompanderAttack,
    InvalidCompanderRelease,
    InvalidCompanderNoiseFloor,
    InvalidAntiAliasScale,
    InvalidSaturationDrive,
    InvalidChargeLeakageCutoff,
    InvalidChargeRetention,
    InvalidClockBleed,
    BufferLengthMismatch,
}

impl BbdDelayError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 192000 Hz 之间且为有限数值",
            Self::InvalidStageCount => "斗链器件级数无效，仅支持 512、1024、2048 或 4096 级",
            Self::InvalidDelayTime => "延迟时间无效，必须在 1.0 至 2000.0 毫秒之间且为有限数值",
            Self::InvalidSmoothingTime => {
                "延迟平滑时间无效，必须在 0.5 至 500.0 毫秒之间且为有限数值"
            }
            Self::InvalidFeedback => "反馈系数无效，必须在 0.0 至 1.15 之间且为有限数值",
            Self::InvalidMix => "干湿混合比无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidLfoRate => "调制振荡器频率无效，必须在 0.0 至 12.0 Hz 之间且为有限数值",
            Self::InvalidLfoDepth => "调制振荡器深度无效，必须在 0.0 至 20.0 毫秒之间且为有限数值",
            Self::InvalidCompanderAttack => {
                "压扩器启动时间无效，必须在 0.2 至 200.0 毫秒之间且为有限数值"
            }
            Self::InvalidCompanderRelease => {
                "压扩器释放时间无效，必须在 5.0 至 1000.0 毫秒之间且为有限数值"
            }
            Self::InvalidCompanderNoiseFloor => {
                "压扩器底噪阈值无效，必须在 0.0 至 0.1 之间且为有限数值"
            }
            Self::InvalidAntiAliasScale => {
                "抗混叠截止缩放系数无效，必须在 0.1 至 0.95 之间且为有限数值"
            }
            Self::InvalidSaturationDrive => {
                "模拟饱和驱动系数无效，必须在 0.1 至 8.0 之间且为有限数值"
            }
            Self::InvalidChargeLeakageCutoff => {
                "电荷泄漏低通截止频率无效，必须在 500.0 至 20000.0 Hz 之间且为有限数值"
            }
            Self::InvalidChargeRetention => "电荷保持系数无效，必须在 0.85 至 1.0 之间且为有限数值",
            Self::InvalidClockBleed => "时钟漏泄底噪电平无效，必须在 0.0 至 0.02 之间且为有限数值",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
        }
    }
}

impl fmt::Display for BbdDelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for BbdDelayError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdStageCount {
    Stages512,
    Stages1024,
    Stages2048,
    Stages4096,
}

impl BbdStageCount {
    pub fn as_usize(self) -> usize {
        match self {
            Self::Stages512 => 512,
            Self::Stages1024 => 1024,
            Self::Stages2048 => 2048,
            Self::Stages4096 => 4096,
        }
    }

    pub fn as_f32(self) -> f32 {
        self.as_usize() as f32
    }

    pub fn from_usize(count: usize) -> Result<Self, BbdDelayError> {
        match count {
            512 => Ok(Self::Stages512),
            1024 => Ok(Self::Stages1024),
            2048 => Ok(Self::Stages2048),
            4096 => Ok(Self::Stages4096),
            _ => Err(BbdDelayError::InvalidStageCount),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbdDelayConfig {
    pub sample_rate_hz: f32,
    pub stage_count: BbdStageCount,
    pub delay_time_ms: f32,
    pub smoothing_time_ms: f32,
    pub feedback: f32,
    pub dry_wet_mix: f32,
    pub lfo_rate_hz: f32,
    pub lfo_depth_ms: f32,
    pub compander_enabled: bool,
    pub compander_attack_ms: f32,
    pub compander_release_ms: f32,
    pub compander_noise_floor: f32,
    pub anti_alias_scale: f32,
    pub saturation_drive: f32,
    pub charge_leakage_hz: f32,
    pub charge_retention: f32,
    pub clock_bleed_level: f32,
}

impl Default for BbdDelayConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            stage_count: BbdStageCount::Stages1024,
            delay_time_ms: 300.0,
            smoothing_time_ms: 25.0,
            feedback: 0.35,
            dry_wet_mix: 0.5,
            lfo_rate_hz: 0.6,
            lfo_depth_ms: 1.5,
            compander_enabled: true,
            compander_attack_ms: 4.0,
            compander_release_ms: 60.0,
            compander_noise_floor: 0.002,
            anti_alias_scale: 0.42,
            saturation_drive: 1.35,
            charge_leakage_hz: 6_500.0,
            charge_retention: 0.996,
            clock_bleed_level: 0.0004,
        }
    }
}

impl BbdDelayConfig {
    pub fn validate(&self) -> Result<(), BbdDelayError> {
        if !is_in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(BbdDelayError::InvalidSampleRate);
        }
        if !is_in_range(self.delay_time_ms, MIN_DELAY_TIME_MS, MAX_DELAY_TIME_MS) {
            return Err(BbdDelayError::InvalidDelayTime);
        }
        if !is_in_range(self.smoothing_time_ms, MIN_SMOOTHING_MS, MAX_SMOOTHING_MS) {
            return Err(BbdDelayError::InvalidSmoothingTime);
        }
        if !is_in_range(self.feedback, 0.0, MAX_FEEDBACK) {
            return Err(BbdDelayError::InvalidFeedback);
        }
        if !is_in_range(self.dry_wet_mix, 0.0, 1.0) {
            return Err(BbdDelayError::InvalidMix);
        }
        if !is_in_range(self.lfo_rate_hz, 0.0, MAX_LFO_RATE_HZ) {
            return Err(BbdDelayError::InvalidLfoRate);
        }
        if !is_in_range(self.lfo_depth_ms, 0.0, MAX_LFO_DEPTH_MS) {
            return Err(BbdDelayError::InvalidLfoDepth);
        }
        if !is_in_range(self.compander_attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS) {
            return Err(BbdDelayError::InvalidCompanderAttack);
        }
        if !is_in_range(self.compander_release_ms, MIN_RELEASE_MS, MAX_RELEASE_MS) {
            return Err(BbdDelayError::InvalidCompanderRelease);
        }
        if !is_in_range(self.compander_noise_floor, 0.0, MAX_NOISE_FLOOR) {
            return Err(BbdDelayError::InvalidCompanderNoiseFloor);
        }
        if !is_in_range(
            self.anti_alias_scale,
            MIN_ANTI_ALIAS_SCALE,
            MAX_ANTI_ALIAS_SCALE,
        ) {
            return Err(BbdDelayError::InvalidAntiAliasScale);
        }
        if !is_in_range(self.saturation_drive, MIN_DRIVE, MAX_DRIVE) {
            return Err(BbdDelayError::InvalidSaturationDrive);
        }
        if !is_in_range(self.charge_leakage_hz, MIN_LEAKAGE_HZ, MAX_LEAKAGE_HZ) {
            return Err(BbdDelayError::InvalidChargeLeakageCutoff);
        }
        if !is_in_range(self.charge_retention, MIN_CHARGE_RETENTION, 1.0) {
            return Err(BbdDelayError::InvalidChargeRetention);
        }
        if !is_in_range(self.clock_bleed_level, 0.0, MAX_CLOCK_BLEED) {
            return Err(BbdDelayError::InvalidClockBleed);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BbdDelayTelemetry {
    pub active_delay_ms: f32,
    pub clock_rate_hz: f32,
    pub filter_cutoff_hz: f32,
    pub compressor_gain: f32,
    pub expander_gain: f32,
    pub lfo_value: f32,
    pub feedback_peak: f32,
    pub dc_offset: f32,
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
        let clean = sanitize_f32(input);
        let out = self.coeff * self.state + (1.0 - self.coeff) * clean;
        self.state = sanitize_f32(out);
        self.state
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadLowpass {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
    cutoff_hz: f32,
}

impl BiquadLowpass {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let mut filter = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
            cutoff_hz: 0.0,
        };
        filter.set_cutoff(cutoff_hz, sample_rate_hz);
        filter
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        let max_cutoff = sample_rate_hz * 0.44;
        let clamped = clamp_f32(sanitize_f32(cutoff_hz), 120.0, max_cutoff);
        if fast_abs(clamped - self.cutoff_hz) < 1.0 && self.cutoff_hz > 0.0 {
            return;
        }
        self.cutoff_hz = clamped;
        let omega = TAU_F32 * clamped / sample_rate_hz;
        let (sin_w, cos_w) = fast_sin_cos_rad(omega);
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_minus_cos = 1.0 - cos_w;
        self.b0 = sanitize_f32(one_minus_cos * 0.5 * inv_a0);
        self.b1 = sanitize_f32(one_minus_cos * inv_a0);
        self.b2 = self.b0;
        self.a1 = sanitize_f32(-2.0 * cos_w * inv_a0);
        self.a2 = sanitize_f32((1.0 - alpha) * inv_a0);
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_f32(input);
        let y = self.b0 * x + self.z1;
        self.z1 = sanitize_f32(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_f32(self.b2 * x - self.a2 * y);
        sanitize_f32(y)
    }
}

#[derive(Debug, Clone, Copy)]
struct CompanderTracker {
    attack_coeff: f32,
    release_coeff: f32,
    noise_floor: f32,
    envelope: f32,
    last_gain: f32,
}

impl CompanderTracker {
    fn new(attack_ms: f32, release_ms: f32, noise_floor: f32, sample_rate_hz: f32) -> Self {
        Self {
            attack_coeff: time_constant_coeff(attack_ms, sample_rate_hz),
            release_coeff: time_constant_coeff(release_ms, sample_rate_hz),
            noise_floor: clamp_f32(noise_floor, 0.0, MAX_NOISE_FLOOR),
            envelope: 0.0,
            last_gain: 1.0,
        }
    }

    fn update_params(
        &mut self,
        attack_ms: f32,
        release_ms: f32,
        noise_floor: f32,
        sample_rate_hz: f32,
    ) {
        self.attack_coeff = time_constant_coeff(attack_ms, sample_rate_hz);
        self.release_coeff = time_constant_coeff(release_ms, sample_rate_hz);
        self.noise_floor = clamp_f32(noise_floor, 0.0, MAX_NOISE_FLOOR);
    }

    fn reset(&mut self) {
        self.envelope = 0.0;
        self.last_gain = 1.0;
    }

    fn update_envelope(&mut self, sample: f32) -> f32 {
        let level = fast_abs(sanitize_f32(sample));
        let coeff = if level > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope = sanitize_f32(coeff * self.envelope + (1.0 - coeff) * level);
        self.envelope
    }

    fn compress(&mut self, sample: f32) -> f32 {
        let clean = sanitize_f32(sample);
        let env = self.update_envelope(clean);
        let floored = if env > self.noise_floor.max(1.0e-4) {
            env
        } else {
            self.noise_floor.max(1.0e-4)
        };
        let gain = clamp_f32(1.0 / fast_sqrt(floored), 0.25, 4.0);
        self.last_gain = sanitize_f32(gain);
        sanitize_f32(clean * self.last_gain)
    }

    fn expand(&mut self, sample: f32) -> f32 {
        let clean = sanitize_f32(sample);
        let env = self.update_envelope(clean);
        let sqrt_env = fast_sqrt(env.max(0.0));
        let gate_scale = if self.noise_floor > 0.0 {
            let ratio = env / (self.noise_floor * 2.0 + 1.0e-6);
            clamp_f32(ratio * ratio, 0.0, 1.0)
        } else {
            1.0
        };
        let gain = clamp_f32(sqrt_env * gate_scale, 0.0, 2.5);
        self.last_gain = sanitize_f32(gain);
        sanitize_f32(clean * self.last_gain)
    }
}

#[derive(Debug, Clone)]
pub struct BbdAnalogDelayCompander {
    config: BbdDelayConfig,
    stages: [f32; MAX_BBD_STAGES],
    write_idx: usize,
    clock_phase: f32,
    clock_bleed_phase: f32,
    prev_input: f32,
    prev_read: f32,
    lfo_phase: f32,
    smoothed_delay_ms: f32,
    delay_smoother_coeff: f32,
    feedback_state: f32,
    dc_block_x1: f32,
    dc_block_y1: f32,
    anti_alias_filter: BiquadLowpass,
    reconstruction_filter: BiquadLowpass,
    leakage_filter: OnePoleLowpass,
    compressor: CompanderTracker,
    expander: CompanderTracker,
    telemetry: BbdDelayTelemetry,
}

impl BbdAnalogDelayCompander {
    pub fn new(config: BbdDelayConfig) -> Result<Self, BbdDelayError> {
        config.validate()?;
        let init_clock = compute_clock_rate_hz(config.stage_count, config.delay_time_ms);
        let init_cutoff =
            compute_adaptive_cutoff_hz(init_clock, config.anti_alias_scale, config.sample_rate_hz);
        Ok(Self {
            stages: [0.0; MAX_BBD_STAGES],
            write_idx: 0,
            clock_phase: 0.0,
            clock_bleed_phase: 0.0,
            prev_input: 0.0,
            prev_read: 0.0,
            lfo_phase: 0.0,
            smoothed_delay_ms: config.delay_time_ms,
            delay_smoother_coeff: time_constant_coeff(
                config.smoothing_time_ms,
                config.sample_rate_hz,
            ),
            feedback_state: 0.0,
            dc_block_x1: 0.0,
            dc_block_y1: 0.0,
            anti_alias_filter: BiquadLowpass::new(init_cutoff, config.sample_rate_hz),
            reconstruction_filter: BiquadLowpass::new(init_cutoff, config.sample_rate_hz),
            leakage_filter: OnePoleLowpass::new(config.charge_leakage_hz, config.sample_rate_hz),
            compressor: CompanderTracker::new(
                config.compander_attack_ms,
                config.compander_release_ms,
                config.compander_noise_floor,
                config.sample_rate_hz,
            ),
            expander: CompanderTracker::new(
                config.compander_attack_ms,
                config.compander_release_ms,
                config.compander_noise_floor,
                config.sample_rate_hz,
            ),
            telemetry: BbdDelayTelemetry {
                active_delay_ms: config.delay_time_ms,
                clock_rate_hz: init_clock,
                filter_cutoff_hz: init_cutoff,
                compressor_gain: 1.0,
                expander_gain: 1.0,
                lfo_value: 0.0,
                feedback_peak: 0.0,
                dc_offset: 0.0,
            },
            config,
        })
    }

    pub fn config(&self) -> &BbdDelayConfig {
        &self.config
    }

    pub fn telemetry(&self) -> BbdDelayTelemetry {
        self.telemetry
    }

    pub fn update_config(&mut self, config: BbdDelayConfig) -> Result<(), BbdDelayError> {
        config.validate()?;
        self.delay_smoother_coeff =
            time_constant_coeff(config.smoothing_time_ms, config.sample_rate_hz);
        self.leakage_filter
            .set_cutoff(config.charge_leakage_hz, config.sample_rate_hz);
        self.compressor.update_params(
            config.compander_attack_ms,
            config.compander_release_ms,
            config.compander_noise_floor,
            config.sample_rate_hz,
        );
        self.expander.update_params(
            config.compander_attack_ms,
            config.compander_release_ms,
            config.compander_noise_floor,
            config.sample_rate_hz,
        );
        self.config = config;
        Ok(())
    }

    pub fn set_delay_time_ms(&mut self, delay_ms: f32) -> Result<(), BbdDelayError> {
        if !is_in_range(delay_ms, MIN_DELAY_TIME_MS, MAX_DELAY_TIME_MS) {
            return Err(BbdDelayError::InvalidDelayTime);
        }
        self.config.delay_time_ms = delay_ms;
        Ok(())
    }

    pub fn set_feedback(&mut self, feedback: f32) -> Result<(), BbdDelayError> {
        if !is_in_range(feedback, 0.0, MAX_FEEDBACK) {
            return Err(BbdDelayError::InvalidFeedback);
        }
        self.config.feedback = feedback;
        Ok(())
    }

    pub fn set_dry_wet_mix(&mut self, mix: f32) -> Result<(), BbdDelayError> {
        if !is_in_range(mix, 0.0, 1.0) {
            return Err(BbdDelayError::InvalidMix);
        }
        self.config.dry_wet_mix = mix;
        Ok(())
    }

    pub fn set_stage_count(&mut self, stage_count: BbdStageCount) {
        self.config.stage_count = stage_count;
    }

    pub fn set_compander_enabled(&mut self, enabled: bool) {
        self.config.compander_enabled = enabled;
    }

    pub fn reset(&mut self) {
        for slot in &mut self.stages {
            *slot = 0.0;
        }
        self.write_idx = 0;
        self.clock_phase = 0.0;
        self.clock_bleed_phase = 0.0;
        self.prev_input = 0.0;
        self.prev_read = 0.0;
        self.lfo_phase = 0.0;
        self.smoothed_delay_ms = self.config.delay_time_ms;
        self.feedback_state = 0.0;
        self.dc_block_x1 = 0.0;
        self.dc_block_y1 = 0.0;
        self.anti_alias_filter.reset();
        self.reconstruction_filter.reset();
        self.leakage_filter.reset();
        self.compressor.reset();
        self.expander.reset();
        let clock_rate = compute_clock_rate_hz(self.config.stage_count, self.config.delay_time_ms);
        let cutoff = compute_adaptive_cutoff_hz(
            clock_rate,
            self.config.anti_alias_scale,
            self.config.sample_rate_hz,
        );
        self.anti_alias_filter
            .set_cutoff(cutoff, self.config.sample_rate_hz);
        self.reconstruction_filter
            .set_cutoff(cutoff, self.config.sample_rate_hz);
        self.telemetry = BbdDelayTelemetry {
            active_delay_ms: self.config.delay_time_ms,
            clock_rate_hz: clock_rate,
            filter_cutoff_hz: cutoff,
            compressor_gain: 1.0,
            expander_gain: 1.0,
            lfo_value: 0.0,
            feedback_peak: 0.0,
            dc_offset: 0.0,
        };
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let dry = sanitize_f32(input);
        self.smoothed_delay_ms = sanitize_f32(
            self.delay_smoother_coeff * self.smoothed_delay_ms
                + (1.0 - self.delay_smoother_coeff) * self.config.delay_time_ms,
        );

        let lfo_value = if self.config.lfo_rate_hz > 0.0 {
            let value = fast_sin_tau(self.lfo_phase);
            self.lfo_phase = wrap_unit_phase(
                self.lfo_phase + self.config.lfo_rate_hz / self.config.sample_rate_hz,
            );
            value
        } else {
            0.0
        };

        let active_delay_ms = clamp_f32(
            self.smoothed_delay_ms + lfo_value * self.config.lfo_depth_ms,
            MIN_DELAY_TIME_MS,
            MAX_DELAY_TIME_MS,
        );
        let clock_rate_hz = compute_clock_rate_hz(self.config.stage_count, active_delay_ms);
        let adaptive_cutoff = compute_adaptive_cutoff_hz(
            clock_rate_hz,
            self.config.anti_alias_scale,
            self.config.sample_rate_hz,
        );
        self.anti_alias_filter
            .set_cutoff(adaptive_cutoff, self.config.sample_rate_hz);
        self.reconstruction_filter
            .set_cutoff(adaptive_cutoff, self.config.sample_rate_hz);

        let comp_in = if self.config.compander_enabled {
            self.compressor.compress(dry)
        } else {
            self.compressor.last_gain = 1.0;
            dry
        };

        let limited_fb = soft_limit_feedback(self.feedback_state * self.config.feedback);
        let summed = sanitize_f32(comp_in + limited_fb);
        let anti_aliased = self.anti_alias_filter.process(summed);

        let clock_inc = clamp_f32(
            (2.0 * clock_rate_hz) / self.config.sample_rate_hz,
            1.0e-4,
            MAX_CLOCK_STEPS_PER_SAMPLE as f32,
        );
        self.clock_phase += clock_inc;
        let mut steps = 0usize;
        let mut total_steps = 0usize;
        while self.clock_phase >= 1.0 && steps < MAX_CLOCK_STEPS_PER_SAMPLE {
            self.clock_phase -= 1.0;
            steps += 1;
        }
        if steps == MAX_CLOCK_STEPS_PER_SAMPLE && self.clock_phase >= 1.0 {
            self.clock_phase = wrap_unit_phase(self.clock_phase);
        }
        total_steps = total_steps.saturating_add(steps);

        if total_steps > 0 {
            let inv_steps = 1.0 / (total_steps as f32);
            let mut idx = 1usize;
            while idx <= total_steps {
                let frac = (idx as f32) * inv_steps;
                let interp_in = self.prev_input + (anti_aliased - self.prev_input) * frac;
                let transferred = self.apply_bucket_nonlinearity(interp_in);
                self.stages[self.write_idx] = sanitize_f32(transferred);
                self.write_idx += 1;
                if self.write_idx >= MAX_BBD_STAGES {
                    self.write_idx = 0;
                }
                idx += 1;
            }
        }
        self.prev_input = anti_aliased;

        let active_stages = self.config.stage_count.as_usize();
        let read_idx = (self.write_idx + MAX_BBD_STAGES - active_stages) % MAX_BBD_STAGES;
        let current_bucket = self.stages[read_idx];
        let raw_delayed = sanitize_f32(
            self.prev_read
                + (current_bucket - self.prev_read) * clamp_f32(self.clock_phase, 0.0, 1.0),
        );
        if total_steps > 0 {
            self.prev_read = current_bucket;
        }

        self.clock_bleed_phase = wrap_unit_phase(self.clock_bleed_phase + clock_inc);
        let bleed = if self.config.clock_bleed_level > 0.0 {
            self.config.clock_bleed_level * fast_sin_tau(self.clock_bleed_phase)
        } else {
            0.0
        };

        let leaked = self.leakage_filter.process(raw_delayed);
        let reconstructed = self.reconstruction_filter.process(leaked);
        let dc_cleaned = self.apply_dc_blocker(reconstructed + bleed);

        let fb_abs = fast_abs(dc_cleaned);
        self.feedback_state = dc_cleaned;

        let wet = if self.config.compander_enabled {
            self.expander.expand(dc_cleaned)
        } else {
            self.expander.last_gain = 1.0;
            dc_cleaned
        };

        let mix = self.config.dry_wet_mix;
        let out = sanitize_f32(dry * (1.0 - mix) + wet * mix);

        self.telemetry = BbdDelayTelemetry {
            active_delay_ms,
            clock_rate_hz,
            filter_cutoff_hz: adaptive_cutoff,
            compressor_gain: self.compressor.last_gain,
            expander_gain: self.expander.last_gain,
            lfo_value,
            feedback_peak: sanitize_f32(fb_abs),
            dc_offset: sanitize_f32(self.dc_block_y1),
        };
        out
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), BbdDelayError> {
        if input.len() != output.len() {
            return Err(BbdDelayError::BufferLengthMismatch);
        }
        let mut idx = 0usize;
        while idx < input.len() {
            output[idx] = self.process_sample(input[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer {
            *sample = self.process_sample(*sample);
        }
    }

    fn apply_bucket_nonlinearity(&self, value: f32) -> f32 {
        let drive = self.config.saturation_drive;
        let shaped = soft_saturate(value, drive);
        sanitize_f32(shaped * self.config.charge_retention)
    }

    fn apply_dc_blocker(&mut self, sample: f32) -> f32 {
        let y = sample - self.dc_block_x1 + 0.995 * self.dc_block_y1;
        self.dc_block_x1 = sanitize_f32(sample);
        self.dc_block_y1 = sanitize_f32(y);
        self.dc_block_y1
    }
}

fn is_in_range(value: f32, min_val: f32, max_val: f32) -> bool {
    value.is_finite() && value >= min_val && value <= max_val
}

fn clamp_f32(value: f32, min_val: f32, max_val: f32) -> f32 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn fast_abs(value: f32) -> f32 {
    if value < 0.0 { -value } else { value }
}

fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || fast_abs(value) < DENORMAL_FLOOR_F32 {
        0.0
    } else {
        value
    }
}

fn wrap_unit_phase(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let truncated = phase as i32 as f32;
    let mut wrapped = phase - truncated;
    if wrapped < 0.0 {
        wrapped += 1.0;
    }
    if wrapped >= 1.0 {
        wrapped -= 1.0;
    }
    wrapped
}

fn fast_sqrt(value: f32) -> f32 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    let mut guess = f32::from_bits((value.to_bits() >> 1) + 0x1fc0_0000);
    if !guess.is_finite() || guess <= 0.0 {
        guess = 1.0;
    }
    let mut iter = 0usize;
    while iter < 4 {
        guess = 0.5 * (guess + value / guess);
        iter += 1;
    }
    sanitize_f32(guess)
}

fn fast_exp_neg(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x <= 0.0 {
        return 1.0;
    }
    if x >= 88.0 {
        return 0.0;
    }
    let mut reduced = x;
    let mut shifts = 0u32;
    while reduced > 0.5 && shifts < 10 {
        reduced *= 0.5;
        shifts += 1;
    }
    let neg = -reduced;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1.0;
    while n <= 8.0 {
        term *= neg / n;
        sum += term;
        n += 1.0;
    }
    let mut out = if sum < 0.0 { 0.0 } else { sum };
    let mut s = 0u32;
    while s < shifts {
        out *= out;
        s += 1;
    }
    sanitize_f32(out)
}

fn fast_tanh(x: f32) -> f32 {
    if !x.is_finite() {
        return if x.is_sign_negative() { -1.0 } else { 1.0 };
    }
    if x >= 0.0 {
        let e = fast_exp_neg(2.0 * x);
        sanitize_f32((1.0 - e) / (1.0 + e))
    } else {
        let e = fast_exp_neg(-2.0 * x);
        sanitize_f32(-(1.0 - e) / (1.0 + e))
    }
}

fn soft_saturate(sample: f32, drive: f32) -> f32 {
    let norm = fast_tanh(drive).max(0.05);
    sanitize_f32(fast_tanh(sample * drive) / norm)
}

fn soft_limit_feedback(sample: f32) -> f32 {
    const FB_CEILING: f32 = 1.05;
    sanitize_f32(fast_tanh(sample / FB_CEILING) * FB_CEILING)
}

fn sin_poly_half_pi(x: f32) -> f32 {
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    let x9 = x7 * x2;
    sanitize_f32(x - x3 / 6.0 + x5 / 120.0 - x7 / 5_040.0 + x9 / 362_880.0)
}

fn fast_sin_cos_rad(angle: f32) -> (f32, f32) {
    let phase = wrap_unit_phase(angle / TAU_F32);
    let mut a = phase * TAU_F32;
    if a > PI_F32 {
        a -= TAU_F32;
    }
    let (s_arg, c_sign) = if a > HALF_PI_F32 {
        (PI_F32 - a, -1.0)
    } else if a < -HALF_PI_F32 {
        (-PI_F32 - a, -1.0)
    } else {
        (a, 1.0)
    };
    let s = sin_poly_half_pi(s_arg);
    let c_sq = (1.0 - s * s).max(0.0);
    let c = c_sign * fast_sqrt(c_sq);
    (sanitize_f32(s), sanitize_f32(c))
}

fn fast_sin_tau(phase: f32) -> f32 {
    let (s, _) = fast_sin_cos_rad(wrap_unit_phase(phase) * TAU_F32);
    s
}

fn time_constant_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let samples = (time_ms * 0.001) * sample_rate_hz;
    if samples <= 0.0 {
        return 0.0;
    }
    fast_exp_neg(1.0 / samples)
}

fn one_pole_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let clamped = clamp_f32(cutoff_hz, 20.0, sample_rate_hz * 0.45);
    fast_exp_neg(TAU_F32 * clamped / sample_rate_hz)
}

fn compute_clock_rate_hz(stage_count: BbdStageCount, delay_time_ms: f32) -> f32 {
    let delay_sec = clamp_f32(delay_time_ms, MIN_DELAY_TIME_MS, MAX_DELAY_TIME_MS) * 0.001;
    let raw_clock = stage_count.as_f32() / (2.0 * delay_sec);
    clamp_f32(raw_clock, 250.0, 200_000.0)
}

fn compute_adaptive_cutoff_hz(
    clock_rate_hz: f32,
    anti_alias_scale: f32,
    sample_rate_hz: f32,
) -> f32 {
    let clock_nyquist = clock_rate_hz * 0.5;
    let target = clock_nyquist * anti_alias_scale;
    clamp_f32(target, 300.0, sample_rate_hz * 0.42)
}

#[cfg(test)]
mod tests;
