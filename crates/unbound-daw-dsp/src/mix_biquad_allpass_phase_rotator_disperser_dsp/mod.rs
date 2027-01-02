#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_STAGES: usize = 16;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 768_000.0;
const MIN_FREQUENCY_HZ: f64 = 10.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_Q: f64 = 0.1;
const MAX_Q: f64 = 20.0;
const MAX_SPREAD_OCTAVES: f64 = 8.0;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 24.0;
const DEFAULT_DENORMAL_THRESHOLD: f64 = 1.0e-24;
const MIN_ENERGY_FLOOR: f64 = 1.0e-24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllpassError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidFrequency,
    InvalidQ,
    InvalidSpreadOctaves,
    InvalidMix,
    InvalidGainDb,
    InvalidDenormalThreshold,
    NonFiniteInput,
    BufferLengthMismatch,
    StageIndexOutOfBounds,
}

impl AllpassError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为 8000 至 768000 Hz 之间的有限正数",
            Self::InvalidStageCount => "级联阶数无效，必须为 1 至 16 级",
            Self::InvalidFrequency => "中心频率无效，必须为 10 Hz 至 0.45 倍采样率之间的有限正数",
            Self::InvalidQ => "Q 值无效，必须为 0.1 至 20.0 之间的有限正数",
            Self::InvalidSpreadOctaves => "频率色散八度范围无效，必须为 0.0 至 8.0 之间的有限数",
            Self::InvalidMix => "干湿比参数无效，必须为 0.0 至 1.0 之间的有限数",
            Self::InvalidGainDb => "输出增益无效，必须为 -24.0 至 24.0 dB 之间的有限数",
            Self::InvalidDenormalThreshold => "非正规数抑制阈值无效，必须为非负有限数且小于 1.0e-6",
            Self::NonFiniteInput => "输入参数或采样包含非有限数值（NaN 或 Inf）",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::StageIndexOutOfBounds => "滤波器级索引超出当前有效级联范围",
        }
    }
}

impl fmt::Display for AllpassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllpassTopology {
    FirstOrder,
    SecondOrder,
}

impl Default for AllpassTopology {
    fn default() -> Self {
        Self::SecondOrder
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrequencySpread {
    Unison,
    Logarithmic,
    Harmonic,
}

impl Default for FrequencySpread {
    fn default() -> Self {
        Self::Logarithmic
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseRotatorPreset {
    VocalAsymmetry,
    BrassDeSpike,
    KickLaserDisperser,
    SnareTransientSmear,
    SubPhaseAlign,
    GentleMastering,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AllpassStageCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl Default for AllpassStageCoeffs {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }
}

impl AllpassStageCoeffs {
    pub fn design_first_order(sample_rate: f64, freq_hz: f64) -> Result<Self, AllpassError> {
        validate_sample_rate(sample_rate)?;
        validate_frequency(freq_hz, sample_rate)?;
        let warped = tan_f64(PI * freq_hz / sample_rate);
        let denom = warped + 1.0;
        if !denom.is_finite() || denom.abs() < MIN_ENERGY_FLOOR {
            return Err(AllpassError::InvalidFrequency);
        }
        let alpha = (warped - 1.0) / denom;
        if !alpha.is_finite() {
            return Err(AllpassError::NonFiniteInput);
        }
        Ok(Self {
            b0: alpha,
            b1: 1.0,
            b2: 0.0,
            a1: alpha,
            a2: 0.0,
        })
    }

    pub fn design_second_order(
        sample_rate: f64,
        freq_hz: f64,
        q: f64,
    ) -> Result<Self, AllpassError> {
        validate_sample_rate(sample_rate)?;
        validate_frequency(freq_hz, sample_rate)?;
        validate_q(q)?;
        let omega = TAU * freq_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        if !a0.is_finite() || a0.abs() < MIN_ENERGY_FLOOR {
            return Err(AllpassError::InvalidQ);
        }
        let inv_a0 = 1.0 / a0;
        let b0 = (1.0 - alpha) * inv_a0;
        let b1 = (-2.0 * cos_w) * inv_a0;
        let b2 = 1.0;
        let a1 = b1;
        let a2 = b0;
        if !b0.is_finite() || !b1.is_finite() {
            return Err(AllpassError::NonFiniteInput);
        }
        Ok(Self { b0, b1, b2, a1, a2 })
    }

    pub fn frequency_response(&self, omega: f64) -> (f64, f64) {
        let (sin_1, cos_1) = sin_cos_f64(-omega);
        let (sin_2, cos_2) = sin_cos_f64(-2.0 * omega);
        let num_re = self.b0 + self.b1 * cos_1 + self.b2 * cos_2;
        let num_im = self.b1 * sin_1 + self.b2 * sin_2;
        let den_re = 1.0 + self.a1 * cos_1 + self.a2 * cos_2;
        let den_im = self.a1 * sin_1 + self.a2 * sin_2;
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq < MIN_ENERGY_FLOOR {
            return (0.0, 0.0);
        }
        let h_re = (num_re * den_re + num_im * den_im) / den_mag_sq;
        let h_im = (num_im * den_re - num_re * den_im) / den_mag_sq;
        let mag = sqrt_f64(h_re * h_re + h_im * h_im);
        let phase = atan2_f64(h_im, h_re);
        (mag, phase)
    }

    pub fn group_delay_samples(&self, omega: f64) -> f64 {
        let delta = 1.0e-5;
        let w_lo = (omega - delta).max(0.0);
        let w_hi = (omega + delta).min(PI);
        let span = w_hi - w_lo;
        if span <= MIN_ENERGY_FLOOR {
            return 0.0;
        }
        let (_, p_lo) = self.frequency_response(w_lo);
        let (_, p_hi) = self.frequency_response(w_hi);
        let mut dp = p_hi - p_lo;
        while dp > PI {
            dp -= TAU;
        }
        while dp < -PI {
            dp += TAU;
        }
        -dp / span
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadDf2tState {
    z1: f64,
    z2: f64,
}

impl Default for BiquadDf2tState {
    fn default() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }
}

impl BiquadDf2tState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(
        &mut self,
        coeffs: &AllpassStageCoeffs,
        input: f64,
        denormal_threshold: f64,
        flush_count: &mut u64,
    ) -> f64 {
        let y = coeffs.b0 * input + self.z1;
        let next_z1 = coeffs.b1 * input - coeffs.a1 * y + self.z2;
        let next_z2 = coeffs.b2 * input - coeffs.a2 * y;
        self.z1 = flush_denormal(next_z1, denormal_threshold, flush_count);
        self.z2 = flush_denormal(next_z2, denormal_threshold, flush_count);
        flush_denormal(y, denormal_threshold, flush_count)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AllpassPhaseRotatorConfig {
    pub sample_rate: f64,
    pub stages: usize,
    pub topology: AllpassTopology,
    pub center_hz: f64,
    pub q: f64,
    pub spread: FrequencySpread,
    pub spread_octaves: f64,
    pub wet_mix: f64,
    pub invert_phase: bool,
    pub output_gain_db: f64,
    pub denormal_threshold: f64,
}

impl Default for AllpassPhaseRotatorConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            stages: 6,
            topology: AllpassTopology::SecondOrder,
            center_hz: 220.0,
            q: 0.707,
            spread: FrequencySpread::Logarithmic,
            spread_octaves: 2.0,
            wet_mix: 1.0,
            invert_phase: false,
            output_gain_db: 0.0,
            denormal_threshold: DEFAULT_DENORMAL_THRESHOLD,
        }
    }
}

impl AllpassPhaseRotatorConfig {
    pub fn from_preset(preset: PhaseRotatorPreset, sample_rate: f64) -> Self {
        match preset {
            PhaseRotatorPreset::VocalAsymmetry => Self {
                sample_rate,
                stages: 6,
                topology: AllpassTopology::FirstOrder,
                center_hz: 240.0,
                q: 0.707,
                spread: FrequencySpread::Logarithmic,
                spread_octaves: 1.5,
                wet_mix: 1.0,
                invert_phase: false,
                output_gain_db: 0.0,
                denormal_threshold: DEFAULT_DENORMAL_THRESHOLD,
            },
            PhaseRotatorPreset::BrassDeSpike => Self {
                sample_rate,
                stages: 8,
                topology: AllpassTopology::SecondOrder,
                center_hz: 420.0,
                q: 0.9,
                spread: FrequencySpread::Logarithmic,
                spread_octaves: 2.5,
                wet_mix: 1.0,
                invert_phase: false,
                output_gain_db: 0.0,
                denormal_threshold: DEFAULT_DENORMAL_THRESHOLD,
            },
            PhaseRotatorPreset::KickLaserDisperser => Self {
                sample_rate,
                stages: 12,
                topology: AllpassTopology::SecondOrder,
                center_hz: 110.0,
                q: 3.5,
                spread: FrequencySpread::Unison,
                spread_octaves: 0.0,
                wet_mix: 1.0,
                invert_phase: false,
                output_gain_db: 0.0,
                denormal_threshold: DEFAULT_DENORMAL_THRESHOLD,
            },
            PhaseRotatorPreset::SnareTransientSmear => Self {
                sample_rate,
                stages: 10,
                topology: AllpassTopology::SecondOrder,
                center_hz: 280.0,
                q: 2.2,
                spread: FrequencySpread::Logarithmic,
                spread_octaves: 1.8,
                wet_mix: 1.0,
                invert_phase: false,
                output_gain_db: 0.0,
                denormal_threshold: DEFAULT_DENORMAL_THRESHOLD,
            },
            PhaseRotatorPreset::SubPhaseAlign => Self {
                sample_rate,
                stages: 2,
                topology: AllpassTopology::SecondOrder,
                center_hz: 80.0,
                q: 1.2,
                spread: FrequencySpread::Unison,
                spread_octaves: 0.0,
                wet_mix: 1.0,
                invert_phase: false,
                output_gain_db: 0.0,
                denormal_threshold: DEFAULT_DENORMAL_THRESHOLD,
            },
            PhaseRotatorPreset::GentleMastering => Self {
                sample_rate,
                stages: 4,
                topology: AllpassTopology::FirstOrder,
                center_hz: 180.0,
                q: 0.707,
                spread: FrequencySpread::Logarithmic,
                spread_octaves: 1.2,
                wet_mix: 0.75,
                invert_phase: false,
                output_gain_db: 0.0,
                denormal_threshold: DEFAULT_DENORMAL_THRESHOLD,
            },
        }
    }

    pub fn validate(&self) -> Result<(), AllpassError> {
        validate_sample_rate(self.sample_rate)?;
        if self.stages < 1 || self.stages > MAX_STAGES {
            return Err(AllpassError::InvalidStageCount);
        }
        validate_frequency(self.center_hz, self.sample_rate)?;
        validate_q(self.q)?;
        if !self.spread_octaves.is_finite()
            || self.spread_octaves < 0.0
            || self.spread_octaves > MAX_SPREAD_OCTAVES
        {
            return Err(AllpassError::InvalidSpreadOctaves);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(AllpassError::InvalidMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_GAIN_DB
            || self.output_gain_db > MAX_GAIN_DB
        {
            return Err(AllpassError::InvalidGainDb);
        }
        if !self.denormal_threshold.is_finite()
            || self.denormal_threshold < 0.0
            || self.denormal_threshold >= 1.0e-6
        {
            return Err(AllpassError::InvalidDenormalThreshold);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrestFactorStats {
    pub peak_pos: f64,
    pub peak_neg: f64,
    pub peak_abs: f64,
    pub rms: f64,
    pub crest_db: f64,
    pub asymmetry_ratio: f64,
}

pub fn measure_crest_factor(samples: &[f64]) -> CrestFactorStats {
    if samples.is_empty() {
        return CrestFactorStats {
            peak_pos: 0.0,
            peak_neg: 0.0,
            peak_abs: 0.0,
            rms: 0.0,
            crest_db: 0.0,
            asymmetry_ratio: 1.0,
        };
    }
    let mut peak_pos = 0.0_f64;
    let mut peak_neg = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for &sample in samples {
        let s = if sample.is_finite() { sample } else { 0.0 };
        if s > peak_pos {
            peak_pos = s;
        }
        if s < peak_neg {
            peak_neg = s;
        }
        sum_sq += s * s;
    }
    let neg_abs = -peak_neg;
    let peak_abs = if peak_pos >= neg_abs {
        peak_pos
    } else {
        neg_abs
    };
    let rms = sqrt_f64(sum_sq / (samples.len() as f64));
    let crest_db = if rms > MIN_ENERGY_FLOOR && peak_abs > MIN_ENERGY_FLOOR {
        20.0 * log10_f64(peak_abs / rms)
    } else {
        0.0
    };
    let hi = if peak_pos >= neg_abs {
        peak_pos
    } else {
        neg_abs
    };
    let lo = if peak_pos <= neg_abs {
        peak_pos
    } else {
        neg_abs
    };
    let asymmetry_ratio = if hi <= MIN_ENERGY_FLOOR {
        1.0
    } else {
        hi / lo.max(1.0e-12)
    };
    CrestFactorStats {
        peak_pos,
        peak_neg,
        peak_abs,
        rms,
        crest_db,
        asymmetry_ratio,
    }
}

pub fn measure_crest_factor_f32(samples: &[f32]) -> CrestFactorStats {
    if samples.is_empty() {
        return CrestFactorStats {
            peak_pos: 0.0,
            peak_neg: 0.0,
            peak_abs: 0.0,
            rms: 0.0,
            crest_db: 0.0,
            asymmetry_ratio: 1.0,
        };
    }
    let mut peak_pos = 0.0_f64;
    let mut peak_neg = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for &sample in samples {
        let s = if sample.is_finite() {
            f64::from(sample)
        } else {
            0.0
        };
        if s > peak_pos {
            peak_pos = s;
        }
        if s < peak_neg {
            peak_neg = s;
        }
        sum_sq += s * s;
    }
    let neg_abs = -peak_neg;
    let peak_abs = if peak_pos >= neg_abs {
        peak_pos
    } else {
        neg_abs
    };
    let rms = sqrt_f64(sum_sq / (samples.len() as f64));
    let crest_db = if rms > MIN_ENERGY_FLOOR && peak_abs > MIN_ENERGY_FLOOR {
        20.0 * log10_f64(peak_abs / rms)
    } else {
        0.0
    };
    let hi = if peak_pos >= neg_abs {
        peak_pos
    } else {
        neg_abs
    };
    let lo = if peak_pos <= neg_abs {
        peak_pos
    } else {
        neg_abs
    };
    let asymmetry_ratio = if hi <= MIN_ENERGY_FLOOR {
        1.0
    } else {
        hi / lo.max(1.0e-12)
    };
    CrestFactorStats {
        peak_pos,
        peak_neg,
        peak_abs,
        rms,
        crest_db,
        asymmetry_ratio,
    }
}

#[derive(Debug, Clone)]
pub struct AllpassPhaseRotatorDsp {
    config: AllpassPhaseRotatorConfig,
    coeffs: [AllpassStageCoeffs; MAX_STAGES],
    stage_freqs: [f64; MAX_STAGES],
    left_state: [BiquadDf2tState; MAX_STAGES],
    right_state: [BiquadDf2tState; MAX_STAGES],
    output_gain_linear: f64,
    denormal_flush_count: u64,
    processed_frames: u64,
}

impl AllpassPhaseRotatorDsp {
    pub fn new(config: AllpassPhaseRotatorConfig) -> Result<Self, AllpassError> {
        config.validate()?;
        let mut dsp = Self {
            config,
            coeffs: [AllpassStageCoeffs::default(); MAX_STAGES],
            stage_freqs: [config.center_hz; MAX_STAGES],
            left_state: [BiquadDf2tState::default(); MAX_STAGES],
            right_state: [BiquadDf2tState::default(); MAX_STAGES],
            output_gain_linear: 1.0,
            denormal_flush_count: 0,
            processed_frames: 0,
        };
        dsp.rebuild_coefficients()?;
        Ok(dsp)
    }

    pub fn from_preset(preset: PhaseRotatorPreset, sample_rate: f64) -> Result<Self, AllpassError> {
        Self::new(AllpassPhaseRotatorConfig::from_preset(preset, sample_rate))
    }

    pub fn reconfigure(&mut self, config: AllpassPhaseRotatorConfig) -> Result<(), AllpassError> {
        config.validate()?;
        let prev_stages = self.config.stages;
        let prev_topology = self.config.topology;
        self.config = config;
        self.rebuild_coefficients()?;
        if config.stages != prev_stages || config.topology != prev_topology {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_STAGES {
            self.left_state[i].reset();
            self.right_state[i].reset();
            i += 1;
        }
    }

    pub fn config(&self) -> &AllpassPhaseRotatorConfig {
        &self.config
    }

    pub fn stage_coeffs(&self, index: usize) -> Result<AllpassStageCoeffs, AllpassError> {
        if index >= self.config.stages {
            return Err(AllpassError::StageIndexOutOfBounds);
        }
        Ok(self.coeffs[index])
    }

    pub fn stage_frequency_hz(&self, index: usize) -> Result<f64, AllpassError> {
        if index >= self.config.stages {
            return Err(AllpassError::StageIndexOutOfBounds);
        }
        Ok(self.stage_freqs[index])
    }

    pub fn cascade_magnitude_at_hz(&self, freq_hz: f64) -> Result<f64, AllpassError> {
        validate_frequency(freq_hz, self.config.sample_rate)?;
        let omega = TAU * freq_hz / self.config.sample_rate;
        let mut mag = 1.0_f64;
        let mut i = 0;
        while i < self.config.stages {
            let (stage_mag, _) = self.coeffs[i].frequency_response(omega);
            mag *= stage_mag;
            i += 1;
        }
        Ok(mag)
    }

    pub fn cascade_phase_rad_at_hz(&self, freq_hz: f64) -> Result<f64, AllpassError> {
        validate_frequency(freq_hz, self.config.sample_rate)?;
        let omega = TAU * freq_hz / self.config.sample_rate;
        let mut phase = 0.0_f64;
        let mut i = 0;
        while i < self.config.stages {
            let (_, stage_phase) = self.coeffs[i].frequency_response(omega);
            phase += stage_phase;
            i += 1;
        }
        if self.config.invert_phase {
            phase += PI;
        }
        Ok(phase)
    }

    pub fn cascade_group_delay_samples_at_hz(&self, freq_hz: f64) -> Result<f64, AllpassError> {
        validate_frequency(freq_hz, self.config.sample_rate)?;
        let omega = TAU * freq_hz / self.config.sample_rate;
        let mut delay = 0.0_f64;
        let mut i = 0;
        while i < self.config.stages {
            delay += self.coeffs[i].group_delay_samples(omega);
            i += 1;
        }
        Ok(delay)
    }

    pub fn cascade_group_delay_ms_at_hz(&self, freq_hz: f64) -> Result<f64, AllpassError> {
        let samples = self.cascade_group_delay_samples_at_hz(freq_hz)?;
        Ok(samples * 1_000.0 / self.config.sample_rate)
    }

    pub fn process_sample_mono(&mut self, input: f64) -> f64 {
        let dry = if input.is_finite() { input } else { 0.0 };
        let mut wet = dry;
        let threshold = self.config.denormal_threshold;
        let mut i = 0;
        while i < self.config.stages {
            wet = self.left_state[i].process(
                &self.coeffs[i],
                wet,
                threshold,
                &mut self.denormal_flush_count,
            );
            i += 1;
        }
        if self.config.invert_phase {
            wet = -wet;
        }
        let mixed = dry * (1.0 - self.config.wet_mix) + wet * self.config.wet_mix;
        self.processed_frames = self.processed_frames.saturating_add(1);
        flush_denormal(
            mixed * self.output_gain_linear,
            threshold,
            &mut self.denormal_flush_count,
        )
    }

    pub fn process_sample_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let dry_l = if left.is_finite() { left } else { 0.0 };
        let dry_r = if right.is_finite() { right } else { 0.0 };
        let mut wet_l = dry_l;
        let mut wet_r = dry_r;
        let threshold = self.config.denormal_threshold;
        let mut i = 0;
        while i < self.config.stages {
            wet_l = self.left_state[i].process(
                &self.coeffs[i],
                wet_l,
                threshold,
                &mut self.denormal_flush_count,
            );
            wet_r = self.right_state[i].process(
                &self.coeffs[i],
                wet_r,
                threshold,
                &mut self.denormal_flush_count,
            );
            i += 1;
        }
        if self.config.invert_phase {
            wet_l = -wet_l;
            wet_r = -wet_r;
        }
        let mix = self.config.wet_mix;
        let out_l = (dry_l * (1.0 - mix) + wet_l * mix) * self.output_gain_linear;
        let out_r = (dry_r * (1.0 - mix) + wet_r * mix) * self.output_gain_linear;
        self.processed_frames = self.processed_frames.saturating_add(1);
        (
            flush_denormal(out_l, threshold, &mut self.denormal_flush_count),
            flush_denormal(out_r, threshold, &mut self.denormal_flush_count),
        )
    }

    pub fn process_block_mono(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), AllpassError> {
        if input.len() != output.len() {
            return Err(AllpassError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            let sample = input[i];
            if !sample.is_finite() {
                return Err(AllpassError::NonFiniteInput);
            }
            output[i] = self.process_sample_mono(sample);
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_mono_in_place(&mut self, buffer: &mut [f64]) -> Result<(), AllpassError> {
        let mut i = 0;
        while i < buffer.len() {
            let sample = buffer[i];
            if !sample.is_finite() {
                return Err(AllpassError::NonFiniteInput);
            }
            buffer[i] = self.process_sample_mono(sample);
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_stereo(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(), AllpassError> {
        let n = left_in.len();
        if right_in.len() != n || left_out.len() != n || right_out.len() != n {
            return Err(AllpassError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < n {
            let l = left_in[i];
            let r = right_in[i];
            if !l.is_finite() || !r.is_finite() {
                return Err(AllpassError::NonFiniteInput);
            }
            let (ol, or) = self.process_sample_stereo(l, r);
            left_out[i] = ol;
            right_out[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_stereo_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), AllpassError> {
        let n = left.len();
        if right.len() != n {
            return Err(AllpassError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < n {
            let l = left[i];
            let r = right[i];
            if !l.is_finite() || !r.is_finite() {
                return Err(AllpassError::NonFiniteInput);
            }
            let (ol, or) = self.process_sample_stereo(l, r);
            left[i] = ol;
            right[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_mono_f32(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), AllpassError> {
        if input.len() != output.len() {
            return Err(AllpassError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            let sample = input[i];
            if !sample.is_finite() {
                return Err(AllpassError::NonFiniteInput);
            }
            output[i] = self.process_sample_mono(f64::from(sample)) as f32;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_stereo_f32_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), AllpassError> {
        let n = left.len();
        if right.len() != n {
            return Err(AllpassError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < n {
            let l = left[i];
            let r = right[i];
            if !l.is_finite() || !r.is_finite() {
                return Err(AllpassError::NonFiniteInput);
            }
            let (ol, or) = self.process_sample_stereo(f64::from(l), f64::from(r));
            left[i] = ol as f32;
            right[i] = or as f32;
            i += 1;
        }
        Ok(())
    }

    pub fn last_denormal_flush_count(&self) -> u64 {
        self.denormal_flush_count
    }

    pub fn processed_frames(&self) -> u64 {
        self.processed_frames
    }

    fn rebuild_coefficients(&mut self) -> Result<(), AllpassError> {
        let sr = self.config.sample_rate;
        let max_hz = sr * MAX_NYQUIST_RATIO;
        let count = self.config.stages;
        let mut i = 0;
        while i < MAX_STAGES {
            if i < count {
                let raw_hz = compute_stage_frequency(
                    self.config.center_hz,
                    self.config.spread,
                    self.config.spread_octaves,
                    i,
                    count,
                );
                let clamped_hz = raw_hz.clamp(MIN_FREQUENCY_HZ, max_hz);
                self.stage_freqs[i] = clamped_hz;
                self.coeffs[i] = match self.config.topology {
                    AllpassTopology::FirstOrder => {
                        AllpassStageCoeffs::design_first_order(sr, clamped_hz)?
                    }
                    AllpassTopology::SecondOrder => {
                        AllpassStageCoeffs::design_second_order(sr, clamped_hz, self.config.q)?
                    }
                };
            } else {
                self.stage_freqs[i] = self.config.center_hz;
                self.coeffs[i] = AllpassStageCoeffs::default();
            }
            i += 1;
        }
        self.output_gain_linear = pow10_f64(self.config.output_gain_db / 20.0);
        if !self.output_gain_linear.is_finite() {
            return Err(AllpassError::InvalidGainDb);
        }
        Ok(())
    }
}

fn compute_stage_frequency(
    center_hz: f64,
    spread: FrequencySpread,
    spread_octaves: f64,
    index: usize,
    count: usize,
) -> f64 {
    if count <= 1 {
        return center_hz;
    }
    match spread {
        FrequencySpread::Unison => center_hz,
        FrequencySpread::Logarithmic => {
            let norm = (index as f64) / ((count - 1) as f64) - 0.5;
            center_hz * pow2_f64(norm * spread_octaves)
        }
        FrequencySpread::Harmonic => center_hz * ((index + 1) as f64),
    }
}

fn validate_sample_rate(sample_rate: f64) -> Result<(), AllpassError> {
    if !sample_rate.is_finite() || sample_rate < MIN_SAMPLE_RATE || sample_rate > MAX_SAMPLE_RATE {
        return Err(AllpassError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_frequency(freq_hz: f64, sample_rate: f64) -> Result<(), AllpassError> {
    let max_hz = sample_rate * MAX_NYQUIST_RATIO;
    if !freq_hz.is_finite() || freq_hz < MIN_FREQUENCY_HZ || freq_hz > max_hz {
        return Err(AllpassError::InvalidFrequency);
    }
    Ok(())
}

fn validate_q(q: f64) -> Result<(), AllpassError> {
    if !q.is_finite() || q < MIN_Q || q > MAX_Q {
        return Err(AllpassError::InvalidQ);
    }
    Ok(())
}

fn flush_denormal(value: f64, threshold: f64, flush_count: &mut u64) -> f64 {
    if !value.is_finite() {
        *flush_count = flush_count.saturating_add(1);
        return 0.0;
    }
    if value != 0.0 && value.abs() < threshold {
        *flush_count = flush_count.saturating_add(1);
        0.0
    } else {
        value
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut g = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 6 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let mut r = x % TAU;
    if r > PI {
        r -= TAU;
    } else if r < -PI {
        r += TAU;
    }
    let mut sign_cos = 1.0_f64;
    if r > FRAC_PI_2 {
        r = PI - r;
        sign_cos = -1.0;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
        sign_cos = -1.0;
    }
    let r2 = r * r;
    let mut sin_term = r;
    let mut sin_sum = r;
    let mut k = 1;
    while k <= 8 {
        sin_term *= -r2 / ((2 * k) as f64 * (2 * k + 1) as f64);
        sin_sum += sin_term;
        k += 1;
    }
    let mut cos_term = 1.0_f64;
    let mut cos_sum = 1.0_f64;
    let mut m = 1;
    while m <= 8 {
        cos_term *= -r2 / ((2 * m - 1) as f64 * (2 * m) as f64);
        cos_sum += cos_term;
        m += 1;
    }
    (sin_sum, cos_sum * sign_cos)
}

fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    s / c
}

fn atan_unit_f64(z: f64) -> f64 {
    let mut x = z.abs();
    let invert = x > 1.0;
    if invert {
        x = 1.0 / x;
    }
    let k = 2.0 - sqrt_f64(3.0);
    let mut reduce = false;
    if x > k {
        let sqrt3 = sqrt_f64(3.0);
        x = (sqrt3 * x - 1.0) / (sqrt3 + x);
        reduce = true;
    }
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1;
    while n <= 9 {
        term *= -x2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    if reduce {
        sum += PI / 6.0;
    }
    if invert {
        sum = FRAC_PI_2 - sum;
    }
    if z < 0.0 { -sum } else { sum }
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_unit_f64(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            atan_unit_f64(y / x) + PI
        } else {
            atan_unit_f64(y / x) - PI
        }
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

fn exp_f64(x: f64) -> f64 {
    let xc = x.clamp(-700.0, 700.0);
    let q = xc / LN_2;
    let k = if q >= 0.0 {
        (q + 0.5) as i64
    } else {
        (q - 0.5) as i64
    };
    let k_f = k as f64;
    let r = xc - k_f * LN_2;
    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    let mut n = 1;
    while n <= 14 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    scale_pow2(sum, k)
}

fn scale_pow2(mut value: f64, exp: i64) -> f64 {
    let mut rem = exp;
    while rem > 0 {
        let step = if rem > 60 { 60 } else { rem };
        value *= (1_u64 << step) as f64;
        rem -= step;
    }
    while rem < 0 {
        let step = if rem < -60 { 60 } else { -rem };
        value /= (1_u64 << step) as f64;
        rem += step;
    }
    value
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    let mut exp = raw_exp - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut n = 1;
    while n <= 10 {
        term *= y2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn pow2_f64(x: f64) -> f64 {
    exp_f64(x * LN_2)
}

#[cfg(test)]
mod tests;
