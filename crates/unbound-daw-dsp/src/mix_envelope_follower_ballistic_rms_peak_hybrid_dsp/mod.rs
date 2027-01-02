#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_ATTACK_MS: f64 = 0.01;
const MAX_ATTACK_MS: f64 = 500.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 5000.0;
const MIN_HOLD_MS: f64 = 0.0;
const MAX_HOLD_MS: f64 = 500.0;
const MIN_RMS_WINDOW_MS: f64 = 0.5;
const MAX_RMS_WINDOW_MS: f64 = 1000.0;
const MIN_CREST_REF_DB: f64 = 0.0;
const MAX_CREST_REF_DB: f64 = 30.0;
const MIN_LINEAR_LEVEL: f64 = 1.0e-12;
const MIN_DB_FLOOR: f64 = -144.0;
const MAX_CHANNELS: usize = 8;
const LN_2: f64 = 0.693_147_180_559_945_3;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;
const LN_10: f64 = 2.302_585_092_994_046;
const INV_LN_10: f64 = 0.434_294_481_903_251_8;
const SQRT_HALF: f64 = 0.707_106_781_186_547_6;
const SQRT_TWO: f64 = 1.414_213_562_373_095_1;
const EXP_MAX_INPUT: f64 = 700.0;
const EXP_MIN_INPUT: f64 = -700.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvelopeDetectorError {
    InvalidSampleRate,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidHoldMs,
    InvalidRmsWindowMs,
    InvalidHybridMix,
    InvalidStereoLink,
    InvalidAdaptiveAmount,
    InvalidCrestReferenceDb,
    InvalidReleaseRange,
    InvalidChannelCount,
    InvalidFrameCount,
    NonFiniteSample,
}

impl EnvelopeDetectorError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 8000 Hz 至 384000 Hz 范围内",
            Self::InvalidAttackMs => "起音时间必须为有限正数且处于 0.01 ms 至 500.0 ms 范围内",
            Self::InvalidReleaseMs => "释放时间必须为有限正数且处于 1.0 ms 至 5000.0 ms 范围内",
            Self::InvalidHoldMs => "保持时间必须为有限非负数且处于 0.0 ms 至 500.0 ms 范围内",
            Self::InvalidRmsWindowMs => {
                "均方根窗口时间必须为有限正数且处于 0.5 ms 至 1000.0 ms 范围内"
            }
            Self::InvalidHybridMix => "峰值与均方根混合权重必须处于 0.0 至 1.0 范围内",
            Self::InvalidStereoLink => "立体声耦合系数必须处于 0.0 至 1.0 范围内",
            Self::InvalidAdaptiveAmount => "自适应释放强度必须处于 0.0 至 1.0 范围内",
            Self::InvalidCrestReferenceDb => "波峰因数参考电平必须处于 0.0 dB 至 30.0 dB 范围内",
            Self::InvalidReleaseRange => "快释放时间不能大于慢释放时间",
            Self::InvalidChannelCount => "声道数必须为 1 至 8 之间的整数",
            Self::InvalidFrameCount => "采样帧长度与缓冲区通道长度不匹配",
            Self::NonFiniteSample => "输入音频采样包含非有限数值",
        }
    }
}

impl fmt::Display for EnvelopeDetectorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectorTopology {
    PeakOnly,
    RmsOnly,
    HybridBlend,
    HybridMax,
    ProgramDependentOpto,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BallisticLaw {
    AnalogRc,
    LogDomain,
    DualStageProgram,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoLinkMode {
    Independent,
    MaxLinked,
    EnergyLinked,
    Blended,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeConfig {
    pub sample_rate_hz: f64,
    pub attack_ms: f64,
    pub release_fast_ms: f64,
    pub release_slow_ms: f64,
    pub hold_ms: f64,
    pub rms_window_ms: f64,
    pub hybrid_mix: f64,
    pub adaptive_amount: f64,
    pub crest_ref_db: f64,
    pub stereo_link_amount: f64,
    pub topology: DetectorTopology,
    pub ballistic_law: BallisticLaw,
    pub link_mode: StereoLinkMode,
}

impl EnvelopeConfig {
    pub fn mastering_glue(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            attack_ms: 10.0,
            release_fast_ms: 80.0,
            release_slow_ms: 650.0,
            hold_ms: 4.0,
            rms_window_ms: 25.0,
            hybrid_mix: 0.35,
            adaptive_amount: 0.72,
            crest_ref_db: 12.0,
            stereo_link_amount: 0.85,
            topology: DetectorTopology::HybridBlend,
            ballistic_law: BallisticLaw::DualStageProgram,
            link_mode: StereoLinkMode::Blended,
        }
    }

    pub fn vocal_transparent(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            attack_ms: 4.0,
            release_fast_ms: 45.0,
            release_slow_ms: 320.0,
            hold_ms: 2.0,
            rms_window_ms: 15.0,
            hybrid_mix: 0.5,
            adaptive_amount: 0.65,
            crest_ref_db: 10.5,
            stereo_link_amount: 0.0,
            topology: DetectorTopology::ProgramDependentOpto,
            ballistic_law: BallisticLaw::AnalogRc,
            link_mode: StereoLinkMode::Independent,
        }
    }

    pub fn drum_bus_punch(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            attack_ms: 12.0,
            release_fast_ms: 35.0,
            release_slow_ms: 260.0,
            hold_ms: 6.0,
            rms_window_ms: 10.0,
            hybrid_mix: 0.78,
            adaptive_amount: 0.8,
            crest_ref_db: 14.0,
            stereo_link_amount: 0.9,
            topology: DetectorTopology::HybridMax,
            ballistic_law: BallisticLaw::LogDomain,
            link_mode: StereoLinkMode::MaxLinked,
        }
    }

    pub fn broadcast_limiter(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            attack_ms: 0.2,
            release_fast_ms: 25.0,
            release_slow_ms: 420.0,
            hold_ms: 8.0,
            rms_window_ms: 8.0,
            hybrid_mix: 0.92,
            adaptive_amount: 0.85,
            crest_ref_db: 9.0,
            stereo_link_amount: 1.0,
            topology: DetectorTopology::HybridMax,
            ballistic_law: BallisticLaw::DualStageProgram,
            link_mode: StereoLinkMode::EnergyLinked,
        }
    }

    pub fn validate(&self) -> Result<(), EnvelopeDetectorError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(EnvelopeDetectorError::InvalidSampleRate);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(EnvelopeDetectorError::InvalidAttackMs);
        }
        if !self.release_fast_ms.is_finite()
            || self.release_fast_ms < MIN_RELEASE_MS
            || self.release_fast_ms > MAX_RELEASE_MS
        {
            return Err(EnvelopeDetectorError::InvalidReleaseMs);
        }
        if !self.release_slow_ms.is_finite()
            || self.release_slow_ms < MIN_RELEASE_MS
            || self.release_slow_ms > MAX_RELEASE_MS
        {
            return Err(EnvelopeDetectorError::InvalidReleaseMs);
        }
        if self.release_fast_ms > self.release_slow_ms {
            return Err(EnvelopeDetectorError::InvalidReleaseRange);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS {
            return Err(EnvelopeDetectorError::InvalidHoldMs);
        }
        if !self.rms_window_ms.is_finite()
            || self.rms_window_ms < MIN_RMS_WINDOW_MS
            || self.rms_window_ms > MAX_RMS_WINDOW_MS
        {
            return Err(EnvelopeDetectorError::InvalidRmsWindowMs);
        }
        if !self.hybrid_mix.is_finite() || self.hybrid_mix < 0.0 || self.hybrid_mix > 1.0 {
            return Err(EnvelopeDetectorError::InvalidHybridMix);
        }
        if !self.stereo_link_amount.is_finite()
            || self.stereo_link_amount < 0.0
            || self.stereo_link_amount > 1.0
        {
            return Err(EnvelopeDetectorError::InvalidStereoLink);
        }
        if !self.adaptive_amount.is_finite()
            || self.adaptive_amount < 0.0
            || self.adaptive_amount > 1.0
        {
            return Err(EnvelopeDetectorError::InvalidAdaptiveAmount);
        }
        if !self.crest_ref_db.is_finite()
            || self.crest_ref_db < MIN_CREST_REF_DB
            || self.crest_ref_db > MAX_CREST_REF_DB
        {
            return Err(EnvelopeDetectorError::InvalidCrestReferenceDb);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeFrameSnapshot {
    pub peak_linear: f64,
    pub rms_linear: f64,
    pub hybrid_linear: f64,
    pub envelope_linear: f64,
    pub envelope_db: f64,
    pub crest_factor_db: f64,
    pub effective_release_ms: f64,
    pub transient_ratio: f64,
    pub hold_active: bool,
    pub slow_stage_linear: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeTelemetry {
    pub max_peak_linear: f64,
    pub max_envelope_db: f64,
    pub min_envelope_db: f64,
    pub avg_crest_factor_db: f64,
    pub avg_release_ms: f64,
    pub max_transient_ratio: f64,
    pub hold_sample_count: u64,
    pub processed_samples: u64,
    pub non_finite_sanitized_count: u64,
}

impl EnvelopeTelemetry {
    fn empty() -> Self {
        Self {
            max_peak_linear: 0.0,
            max_envelope_db: MIN_DB_FLOOR,
            min_envelope_db: 0.0,
            avg_crest_factor_db: 0.0,
            avg_release_ms: 0.0,
            max_transient_ratio: 0.0,
            hold_sample_count: 0,
            processed_samples: 0,
            non_finite_sanitized_count: 0,
        }
    }

    fn record(&mut self, snap: &EnvelopeFrameSnapshot, sanitized: bool) {
        if sanitized {
            self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(1);
        }
        if snap.peak_linear > self.max_peak_linear {
            self.max_peak_linear = snap.peak_linear;
        }
        if snap.envelope_db > self.max_envelope_db {
            self.max_envelope_db = snap.envelope_db;
        }
        if self.processed_samples == 0 || snap.envelope_db < self.min_envelope_db {
            self.min_envelope_db = snap.envelope_db;
        }
        if snap.transient_ratio > self.max_transient_ratio {
            self.max_transient_ratio = snap.transient_ratio;
        }
        if snap.hold_active {
            self.hold_sample_count = self.hold_sample_count.saturating_add(1);
        }
        let next_count = self.processed_samples.saturating_add(1);
        let inv = 1.0 / (next_count as f64);
        self.avg_crest_factor_db += (snap.crest_factor_db - self.avg_crest_factor_db) * inv;
        self.avg_release_ms += (snap.effective_release_ms - self.avg_release_ms) * inv;
        self.processed_samples = next_count;
    }
}

#[derive(Clone, Copy, Debug)]
struct DerivedCoefficients {
    attack_coeff: f64,
    rms_coeff: f64,
    peak_decay_coeff: f64,
    hold_samples: u32,
    slow_stage_blend_coeff: f64,
}

impl DerivedCoefficients {
    fn from_config(config: &EnvelopeConfig) -> Self {
        let attack_coeff = tau_ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        let rms_coeff = tau_ms_to_coeff(config.rms_window_ms, config.sample_rate_hz);
        let peak_decay_ms = clamp_f64(config.release_fast_ms * 0.25, 0.5, 40.0);
        let peak_decay_coeff = tau_ms_to_coeff(peak_decay_ms, config.sample_rate_hz);
        let hold_raw = (config.hold_ms * 0.001) * config.sample_rate_hz;
        let hold_samples = if hold_raw <= 0.0 {
            0
        } else if hold_raw >= (u32::MAX as f64) {
            u32::MAX
        } else {
            (hold_raw + 0.5) as u32
        };
        let slow_stage_blend_coeff =
            tau_ms_to_coeff(config.release_slow_ms * 1.5, config.sample_rate_hz);
        Self {
            attack_coeff,
            rms_coeff,
            peak_decay_coeff,
            hold_samples,
            slow_stage_blend_coeff,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HybridBallisticEnvelopeFollower {
    config: EnvelopeConfig,
    coeffs: DerivedCoefficients,
    peak_state: f64,
    rms_sq_state: f64,
    envelope_state: f64,
    slow_stage_state: f64,
    hold_remaining: u32,
    telemetry: EnvelopeTelemetry,
}

impl HybridBallisticEnvelopeFollower {
    pub fn new(config: EnvelopeConfig) -> Result<Self, EnvelopeDetectorError> {
        config.validate()?;
        let coeffs = DerivedCoefficients::from_config(&config);
        Ok(Self {
            config,
            coeffs,
            peak_state: 0.0,
            rms_sq_state: 0.0,
            envelope_state: 0.0,
            slow_stage_state: 0.0,
            hold_remaining: 0,
            telemetry: EnvelopeTelemetry::empty(),
        })
    }

    pub fn set_config(&mut self, config: EnvelopeConfig) -> Result<(), EnvelopeDetectorError> {
        config.validate()?;
        self.config = config;
        self.coeffs = DerivedCoefficients::from_config(&config);
        if self.hold_remaining > self.coeffs.hold_samples {
            self.hold_remaining = self.coeffs.hold_samples;
        }
        Ok(())
    }

    pub fn config(&self) -> EnvelopeConfig {
        self.config
    }

    pub fn telemetry(&self) -> EnvelopeTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = EnvelopeTelemetry::empty();
    }

    pub fn reset(&mut self) {
        self.peak_state = 0.0;
        self.rms_sq_state = 0.0;
        self.envelope_state = 0.0;
        self.slow_stage_state = 0.0;
        self.hold_remaining = 0;
        self.telemetry = EnvelopeTelemetry::empty();
    }

    pub fn process_sample(&mut self, input: f64) -> EnvelopeFrameSnapshot {
        let sanitized = !input.is_finite();
        let clean = if sanitized { 0.0 } else { input };
        let abs_val = abs_f64(clean);
        self.update_detectors(abs_val);
        self.step_ballistic_from_target(self.compute_target_detector(), sanitized)
    }

    fn update_detectors(&mut self, abs_val: f64) {
        if abs_val >= self.peak_state {
            self.peak_state = abs_val;
        } else {
            self.peak_state = self.peak_state * self.coeffs.peak_decay_coeff
                + abs_val * (1.0 - self.coeffs.peak_decay_coeff);
        }
        let sq = abs_val * abs_val;
        self.rms_sq_state =
            self.rms_sq_state * self.coeffs.rms_coeff + sq * (1.0 - self.coeffs.rms_coeff);
        if self.rms_sq_state < 0.0 || !self.rms_sq_state.is_finite() {
            self.rms_sq_state = 0.0;
        }
    }

    fn compute_target_detector(&self) -> f64 {
        let rms_lin = sqrt_f64(self.rms_sq_state);
        match self.config.topology {
            DetectorTopology::PeakOnly => self.peak_state,
            DetectorTopology::RmsOnly => rms_lin,
            DetectorTopology::HybridBlend => {
                let w = self.config.hybrid_mix;
                self.peak_state * w + rms_lin * (1.0 - w)
            }
            DetectorTopology::HybridMax => {
                let scaled_peak = self.peak_state * self.config.hybrid_mix;
                max_f64(scaled_peak, rms_lin)
            }
            DetectorTopology::ProgramDependentOpto => {
                let blended = self.peak_state * self.config.hybrid_mix
                    + rms_lin * (1.0 - self.config.hybrid_mix);
                let opto_weight = clamp_f64(self.slow_stage_state * 2.0, 0.0, 0.65);
                blended * (1.0 - opto_weight) + rms_lin * opto_weight
            }
        }
    }

    fn compute_adaptive_release_ms(&self, rms_lin: f64) -> (f64, f64, f64) {
        let peak_db = linear_to_db(max_f64(self.peak_state, MIN_LINEAR_LEVEL));
        let rms_db = linear_to_db(max_f64(rms_lin, MIN_LINEAR_LEVEL));
        let crest_db = clamp_f64(peak_db - rms_db, 0.0, 48.0);
        let ref_db = max_f64(self.config.crest_ref_db, 1.0);
        let transient_ratio = clamp_f64(crest_db / ref_db, 0.0, 1.0);
        let memory_load = clamp_f64(self.slow_stage_state * 1.5, 0.0, 1.0);
        let slow_bias = clamp_f64((1.0 - transient_ratio) * 0.7 + memory_load * 0.3, 0.0, 1.0);
        let effective_bias = slow_bias * self.config.adaptive_amount;
        let release_ms = self.config.release_fast_ms
            + (self.config.release_slow_ms - self.config.release_fast_ms) * effective_bias;
        (release_ms, crest_db, transient_ratio)
    }

    fn step_ballistic_from_target(
        &mut self,
        target: f64,
        sanitized: bool,
    ) -> EnvelopeFrameSnapshot {
        let clean_target = if target.is_finite() && target > 0.0 {
            target
        } else {
            0.0
        };
        let rms_lin = sqrt_f64(self.rms_sq_state);
        let (effective_release_ms, crest_factor_db, transient_ratio) =
            self.compute_adaptive_release_ms(rms_lin);

        let mut hold_active = false;
        if clean_target > self.envelope_state {
            let a = self.coeffs.attack_coeff;
            self.envelope_state = self.envelope_state * a + clean_target * (1.0 - a);
            self.hold_remaining = self.coeffs.hold_samples;
        } else if self.hold_remaining > 0 {
            self.hold_remaining -= 1;
            hold_active = true;
        } else {
            let prev_env = self.envelope_state;
            let r_coeff = tau_ms_to_coeff(effective_release_ms, self.config.sample_rate_hz);
            match self.config.ballistic_law {
                BallisticLaw::AnalogRc => {
                    self.envelope_state = prev_env * r_coeff + clean_target * (1.0 - r_coeff);
                }
                BallisticLaw::LogDomain => {
                    let cur_db = linear_to_db(max_f64(prev_env, MIN_LINEAR_LEVEL));
                    let tgt_db = linear_to_db(max_f64(clean_target, MIN_LINEAR_LEVEL));
                    let drop_db =
                        (24.0 / (effective_release_ms * 0.001)) / self.config.sample_rate_hz;
                    let next_db = max_f64(tgt_db, cur_db - drop_db);
                    self.envelope_state = if next_db <= MIN_DB_FLOOR + 0.5 && clean_target == 0.0 {
                        0.0
                    } else {
                        db_to_linear(next_db)
                    };
                }
                BallisticLaw::DualStageProgram => {
                    let fast_val = prev_env * r_coeff + clean_target * (1.0 - r_coeff);
                    let slow_coeff =
                        tau_ms_to_coeff(self.config.release_slow_ms, self.config.sample_rate_hz);
                    let slow_val = prev_env * slow_coeff + clean_target * (1.0 - slow_coeff);
                    let blend = clamp_f64(self.config.adaptive_amount * 0.55, 0.0, 0.55);
                    self.envelope_state =
                        fast_val * (1.0 - blend) + max_f64(fast_val, slow_val) * blend;
                }
            }
            if self.envelope_state > prev_env {
                self.envelope_state = prev_env;
            }
        }

        if self.envelope_state < MIN_LINEAR_LEVEL && clean_target == 0.0 {
            self.envelope_state = 0.0;
        }

        let s_coeff = self.coeffs.slow_stage_blend_coeff;
        if self.envelope_state >= self.slow_stage_state {
            let up_coeff = tau_ms_to_coeff(
                self.config.release_fast_ms * 0.5,
                self.config.sample_rate_hz,
            );
            self.slow_stage_state =
                self.slow_stage_state * up_coeff + self.envelope_state * (1.0 - up_coeff);
        } else {
            self.slow_stage_state =
                self.slow_stage_state * s_coeff + self.envelope_state * (1.0 - s_coeff);
        }

        let envelope_db = if self.envelope_state <= MIN_LINEAR_LEVEL {
            MIN_DB_FLOOR
        } else {
            linear_to_db(self.envelope_state)
        };

        let snap = EnvelopeFrameSnapshot {
            peak_linear: self.peak_state,
            rms_linear: rms_lin,
            hybrid_linear: clean_target,
            envelope_linear: self.envelope_state,
            envelope_db,
            crest_factor_db,
            effective_release_ms,
            transient_ratio,
            hold_active,
            slow_stage_linear: self.slow_stage_state,
        };
        self.telemetry.record(&snap, sanitized);
        snap
    }

    pub fn process_block_inplace(
        &mut self,
        samples: &[f64],
        out_envelope: &mut [f64],
    ) -> Result<EnvelopeTelemetry, EnvelopeDetectorError> {
        if samples.len() != out_envelope.len() {
            return Err(EnvelopeDetectorError::InvalidFrameCount);
        }
        let mut block_tel = EnvelopeTelemetry::empty();
        for (idx, &sample) in samples.iter().enumerate() {
            let sanitized = !sample.is_finite();
            let snap = self.process_sample(sample);
            out_envelope[idx] = snap.envelope_linear;
            block_tel.record(&snap, sanitized);
        }
        Ok(block_tel)
    }

    pub fn process_block_strict_db(
        &mut self,
        samples: &[f64],
        out_db: &mut [f64],
    ) -> Result<EnvelopeTelemetry, EnvelopeDetectorError> {
        if samples.len() != out_db.len() {
            return Err(EnvelopeDetectorError::InvalidFrameCount);
        }
        for &s in samples {
            if !s.is_finite() {
                return Err(EnvelopeDetectorError::NonFiniteSample);
            }
        }
        let mut block_tel = EnvelopeTelemetry::empty();
        for (idx, &sample) in samples.iter().enumerate() {
            let snap = self.process_sample(sample);
            out_db[idx] = snap.envelope_db;
            block_tel.record(&snap, false);
        }
        Ok(block_tel)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StereoBallisticEnvelopeFollower {
    left: HybridBallisticEnvelopeFollower,
    right: HybridBallisticEnvelopeFollower,
}

impl StereoBallisticEnvelopeFollower {
    pub fn new(config: EnvelopeConfig) -> Result<Self, EnvelopeDetectorError> {
        let left = HybridBallisticEnvelopeFollower::new(config)?;
        let right = HybridBallisticEnvelopeFollower::new(config)?;
        Ok(Self { left, right })
    }

    pub fn set_config(&mut self, config: EnvelopeConfig) -> Result<(), EnvelopeDetectorError> {
        config.validate()?;
        self.left.set_config(config)?;
        self.right.set_config(config)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(
        &mut self,
        left_in: f64,
        right_in: f64,
    ) -> (EnvelopeFrameSnapshot, EnvelopeFrameSnapshot) {
        let l_san = !left_in.is_finite();
        let r_san = !right_in.is_finite();
        let l_abs = if l_san { 0.0 } else { abs_f64(left_in) };
        let r_abs = if r_san { 0.0 } else { abs_f64(right_in) };

        self.left.update_detectors(l_abs);
        self.right.update_detectors(r_abs);

        let l_raw = self.left.compute_target_detector();
        let r_raw = self.right.compute_target_detector();
        let link = self.left.config.stereo_link_amount;

        let (l_tgt, r_tgt) = match self.left.config.link_mode {
            StereoLinkMode::Independent => (l_raw, r_raw),
            StereoLinkMode::MaxLinked => {
                let common = max_f64(l_raw, r_raw);
                (common, common)
            }
            StereoLinkMode::EnergyLinked => {
                let common = sqrt_f64(0.5 * (l_raw * l_raw + r_raw * r_raw));
                (common, common)
            }
            StereoLinkMode::Blended => {
                let common = max_f64(l_raw, r_raw);
                (
                    l_raw * (1.0 - link) + common * link,
                    r_raw * (1.0 - link) + common * link,
                )
            }
        };

        let l_snap = self.left.step_ballistic_from_target(l_tgt, l_san);
        let r_snap = self.right.step_ballistic_from_target(r_tgt, r_san);
        (l_snap, r_snap)
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(EnvelopeTelemetry, EnvelopeTelemetry), EnvelopeDetectorError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(EnvelopeDetectorError::InvalidFrameCount);
        }
        let mut l_tel = EnvelopeTelemetry::empty();
        let mut r_tel = EnvelopeTelemetry::empty();
        for i in 0..len {
            let l_san = !left_in[i].is_finite();
            let r_san = !right_in[i].is_finite();
            let (ls, rs) = self.process_frame(left_in[i], right_in[i]);
            left_out[i] = ls.envelope_linear;
            right_out[i] = rs.envelope_linear;
            l_tel.record(&ls, l_san);
            r_tel.record(&rs, r_san);
        }
        Ok((l_tel, r_tel))
    }

    pub fn telemetry(&self) -> (EnvelopeTelemetry, EnvelopeTelemetry) {
        (self.left.telemetry(), self.right.telemetry())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MultiChannelBallisticEnvelopeFollower {
    channel_count: usize,
    followers: [HybridBallisticEnvelopeFollower; MAX_CHANNELS],
}

impl MultiChannelBallisticEnvelopeFollower {
    pub fn new(
        channel_count: usize,
        config: EnvelopeConfig,
    ) -> Result<Self, EnvelopeDetectorError> {
        if channel_count == 0 || channel_count > MAX_CHANNELS {
            return Err(EnvelopeDetectorError::InvalidChannelCount);
        }
        let proto = HybridBallisticEnvelopeFollower::new(config)?;
        Ok(Self {
            channel_count,
            followers: [proto; MAX_CHANNELS],
        })
    }

    pub fn channel_count(&self) -> usize {
        self.channel_count
    }

    pub fn reset(&mut self) {
        for ch in 0..self.channel_count {
            self.followers[ch].reset();
        }
    }

    pub fn process_frame(
        &mut self,
        input_frame: &[f64],
        output_envelope: &mut [f64],
    ) -> Result<f64, EnvelopeDetectorError> {
        if input_frame.len() != self.channel_count || output_envelope.len() != self.channel_count {
            return Err(EnvelopeDetectorError::InvalidFrameCount);
        }
        let mut raw_targets = [0.0; MAX_CHANNELS];
        let mut sanitized_flags = [false; MAX_CHANNELS];
        let mut max_raw = 0.0;
        let mut sum_sq = 0.0;

        for ch in 0..self.channel_count {
            let s = input_frame[ch];
            let san = !s.is_finite();
            sanitized_flags[ch] = san;
            let a = if san { 0.0 } else { abs_f64(s) };
            self.followers[ch].update_detectors(a);
            let tgt = self.followers[ch].compute_target_detector();
            raw_targets[ch] = tgt;
            if tgt > max_raw {
                max_raw = tgt;
            }
            sum_sq += tgt * tgt;
        }

        let energy_common = sqrt_f64(sum_sq / (self.channel_count as f64));
        let mode = self.followers[0].config.link_mode;
        let link = self.followers[0].config.stereo_link_amount;
        let mut max_env = 0.0;

        for ch in 0..self.channel_count {
            let raw = raw_targets[ch];
            let target = match mode {
                StereoLinkMode::Independent => raw,
                StereoLinkMode::MaxLinked => max_raw,
                StereoLinkMode::EnergyLinked => energy_common,
                StereoLinkMode::Blended => raw * (1.0 - link) + max_raw * link,
            };
            let snap = self.followers[ch].step_ballistic_from_target(target, sanitized_flags[ch]);
            output_envelope[ch] = snap.envelope_linear;
            if snap.envelope_linear > max_env {
                max_env = snap.envelope_linear;
            }
        }
        Ok(max_env)
    }
}

pub fn tau_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if !time_ms.is_finite()
        || !sample_rate_hz.is_finite()
        || time_ms <= 0.0
        || sample_rate_hz <= 0.0
    {
        return 0.0;
    }
    let samples = (time_ms * 0.001) * sample_rate_hz;
    if samples <= 1.0e-9 {
        return 0.0;
    }
    clamp_f64(exp_f64(-1.0 / samples), 0.0, 0.999_999_9)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_LINEAR_LEVEL {
        return MIN_DB_FLOOR;
    }
    clamp_f64(20.0 * log10_f64(linear), MIN_DB_FLOOR, 96.0)
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_DB_FLOOR {
        return 0.0;
    }
    let clamped = clamp_f64(db, MIN_DB_FLOOR, 96.0);
    pow10_f64(clamped * 0.05)
}

pub fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

pub fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

pub fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if !x.is_finite() {
        lo
    } else if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

pub fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x >= EXP_MAX_INPUT {
        return f64::INFINITY;
    }
    if x <= EXP_MIN_INPUT {
        return 0.0;
    }
    let k_float = x * INV_LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i64
    } else {
        (k_float - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;
    let r2 = r * r;
    let mut poly = 1.0 / 3_628_800.0;
    poly = poly * r + 1.0 / 362_880.0;
    poly = poly * r + 1.0 / 40_320.0;
    poly = poly * r + 1.0 / 5040.0;
    poly = poly * r + 1.0 / 720.0;
    poly = poly * r + 1.0 / 120.0;
    poly = poly * r + 1.0 / 24.0;
    poly = poly * r + 1.0 / 6.0;
    poly = poly * r + 0.5;
    let exp_r = 1.0 + r + r2 * poly;
    ldexp_f64(exp_r, k)
}

pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp_bits = ((bits >> 52) & 0x7ff) as i64;
    let mut k = exp_bits - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    if m > SQRT_TWO {
        m *= 0.5;
        k += 1;
    } else if m < SQRT_HALF {
        m *= 2.0;
        k -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut poly = 1.0 / 19.0;
    poly = poly * t2 + 1.0 / 17.0;
    poly = poly * t2 + 1.0 / 15.0;
    poly = poly * t2 + 1.0 / 13.0;
    poly = poly * t2 + 1.0 / 11.0;
    poly = poly * t2 + 1.0 / 9.0;
    poly = poly * t2 + 1.0 / 7.0;
    poly = poly * t2 + 1.0 / 5.0;
    poly = poly * t2 + 1.0 / 3.0;
    poly = poly * t2 + 1.0;
    2.0 * t * poly + (k as f64) * LN_2
}

pub fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN_10
}

pub fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn ldexp_f64(x: f64, exp: i64) -> f64 {
    if exp <= -1022 {
        return 0.0;
    }
    if exp >= 1023 {
        return f64::INFINITY;
    }
    let scale_bits = ((exp + 1023) as u64) << 52;
    x * f64::from_bits(scale_bits)
}

#[cfg(test)]
mod tests;
