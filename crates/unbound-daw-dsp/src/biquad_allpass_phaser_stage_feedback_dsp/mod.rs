#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_STAGES: usize = 2;
const MAX_STAGES: usize = 12;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_SWEEP_FREQ_HZ: f64 = 20.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_STAGE_Q: f64 = 0.1;
const MAX_STAGE_Q: f64 = 16.0;
const MAX_LFO_RATE_HZ: f64 = 20.0;
const MAX_FEEDBACK_ABS: f64 = 0.98;
const MAX_CROSS_FEEDBACK_ABS: f64 = 0.5;
const MIN_FEEDBACK_CEILING: f64 = 0.25;
const MAX_FEEDBACK_CEILING: f64 = 8.0;
const MIN_SATURATION_DRIVE: f64 = 0.25;
const MAX_SATURATION_DRIVE: f64 = 6.0;
const MAX_STAGE_SPREAD_OCTAVES: f64 = 1.5;
const MAX_OUTPUT_GAIN: f64 = 4.0;
const MAX_SMOOTH_MS: f64 = 200.0;
const DC_BLOCKER_CUTOFF_HZ: f64 = 15.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const DIVERGENCE_ENV_RELEASE_HZ: f64 = 25.0;
const DIVERGENCE_ENV_ATTACK_HZ: f64 = 250.0;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const LN2: f64 = core::f64::consts::LN_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaserError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidFrequencyRange,
    InvalidStageQ,
    InvalidLfoRate,
    InvalidLfoDepth,
    InvalidManualOffset,
    InvalidStereoPhaseOffset,
    InvalidFeedback,
    InvalidCrossFeedback,
    CombinedFeedbackExceedsLimit,
    InvalidFeedbackCeiling,
    InvalidSaturationDrive,
    InvalidMix,
    InvalidOutputGain,
    InvalidStageSpread,
    InvalidSmoothingTime,
    InvalidLfoPhase,
    InvalidAnalysisFrequency,
    ChannelLengthMismatch,
    OddInterleavedLength,
}

impl PhaserError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidStageCount => "全通级数无效：必须位于 2 至 12 级之间",
            Self::InvalidFrequencyRange => {
                "扫频频率范围无效：需满足 20 Hz <= 最低频率 <= 最高频率 <= 0.45 倍采样率"
            }
            Self::InvalidStageQ => "品质因数无效：必须为有限值且位于 0.1 至 16.0 之间",
            Self::InvalidLfoRate => "低频振荡速率无效：必须为有限值且位于 0.0 Hz 至 20.0 Hz 之间",
            Self::InvalidLfoDepth => "低频振荡深度无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidManualOffset => "手动频偏位置无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidStereoPhaseOffset => {
                "立体声相位差无效：必须为有限值且位于 0.0 至 360.0 度之间"
            }
            Self::InvalidFeedback => "反馈系数无效：必须为有限值且绝对值不超过 0.98",
            Self::InvalidCrossFeedback => "立体声交叉反馈系数无效：必须为有限值且绝对值不超过 0.50",
            Self::CombinedFeedbackExceedsLimit => "主反馈与交叉反馈绝对值之和超过防发散上限 0.98",
            Self::InvalidFeedbackCeiling => {
                "反馈软限幅上限无效：必须为有限值且位于 0.25 至 8.0 之间"
            }
            Self::InvalidSaturationDrive => "反馈饱和驱动无效：必须为有限值且位于 0.25 至 6.0 之间",
            Self::InvalidMix => "干湿混合比无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputGain => "输出增益无效：必须为有限值且位于 0.0 至 4.0 之间",
            Self::InvalidStageSpread => "级间频偏展开无效：必须为有限值且绝对值不超过 1.5 倍频程",
            Self::InvalidSmoothingTime => {
                "系数平滑时间无效：必须为有限值且位于 0.0 至 200.0 毫秒之间"
            }
            Self::InvalidLfoPhase => "低频振荡相位无效：必须为有限值",
            Self::InvalidAnalysisFrequency => {
                "频响查询频率无效：必须为有限值且位于 0.0 Hz 至奈奎斯特频率之间"
            }
            Self::ChannelLengthMismatch => "左右声道缓冲区长度不一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for PhaserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SmoothSquare,
    ExpSine,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFrame {
    pub left: f64,
    pub right: f64,
}

impl StereoFrame {
    pub fn new(left: f64, right: f64) -> Self {
        Self { left, right }
    }

    pub fn mono(sample: f64) -> Self {
        Self {
            left: sample,
            right: sample,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaserConfig {
    pub sample_rate_hz: f64,
    pub stages: usize,
    pub min_freq_hz: f64,
    pub max_freq_hz: f64,
    pub stage_q: f64,
    pub stage_spread_octaves: f64,
    pub lfo_rate_hz: f64,
    pub lfo_depth: f64,
    pub manual_offset: f64,
    pub stereo_phase_offset_deg: f64,
    pub lfo_waveform: LfoWaveform,
    pub feedback: f64,
    pub cross_feedback: f64,
    pub feedback_ceiling: f64,
    pub saturation_drive: f64,
    pub mix: f64,
    pub invert_wet: bool,
    pub output_gain: f64,
    pub coeff_smooth_ms: f64,
}

impl Default for PhaserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            stages: 6,
            min_freq_hz: 180.0,
            max_freq_hz: 3_600.0,
            stage_q: 0.707_106_781_186_547_6,
            stage_spread_octaves: 0.0,
            lfo_rate_hz: 0.6,
            lfo_depth: 0.85,
            manual_offset: 0.5,
            stereo_phase_offset_deg: 90.0,
            lfo_waveform: LfoWaveform::Sine,
            feedback: 0.45,
            cross_feedback: 0.0,
            feedback_ceiling: 1.5,
            saturation_drive: 1.0,
            mix: 0.5,
            invert_wet: false,
            output_gain: 1.0,
            coeff_smooth_ms: 4.0,
        }
    }
}

impl PhaserConfig {
    pub fn validate(&self) -> Result<(), PhaserError> {
        use PhaserError as E;
        let max_f = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        if !(MIN_STAGES..=MAX_STAGES).contains(&self.stages) {
            return Err(E::InvalidStageCount);
        }
        let r = check_range;
        r(
            self.sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            E::InvalidSampleRate,
        )?;
        r(
            self.min_freq_hz,
            MIN_SWEEP_FREQ_HZ,
            max_f,
            E::InvalidFrequencyRange,
        )?;
        r(
            self.max_freq_hz,
            self.min_freq_hz,
            max_f,
            E::InvalidFrequencyRange,
        )?;
        r(self.stage_q, MIN_STAGE_Q, MAX_STAGE_Q, E::InvalidStageQ)?;
        r(
            self.stage_spread_octaves,
            -1.5,
            MAX_STAGE_SPREAD_OCTAVES,
            E::InvalidStageSpread,
        )?;
        r(self.lfo_rate_hz, 0.0, MAX_LFO_RATE_HZ, E::InvalidLfoRate)?;
        r(self.lfo_depth, 0.0, 1.0, E::InvalidLfoDepth)?;
        r(self.manual_offset, 0.0, 1.0, E::InvalidManualOffset)?;
        r(
            self.stereo_phase_offset_deg,
            0.0,
            360.0,
            E::InvalidStereoPhaseOffset,
        )?;
        r(
            self.feedback,
            -MAX_FEEDBACK_ABS,
            MAX_FEEDBACK_ABS,
            E::InvalidFeedback,
        )?;
        r(
            self.cross_feedback,
            -0.5,
            MAX_CROSS_FEEDBACK_ABS,
            E::InvalidCrossFeedback,
        )?;
        if self.feedback.abs() + self.cross_feedback.abs() > MAX_FEEDBACK_ABS + 1.0e-12 {
            return Err(E::CombinedFeedbackExceedsLimit);
        }
        r(
            self.feedback_ceiling,
            MIN_FEEDBACK_CEILING,
            MAX_FEEDBACK_CEILING,
            E::InvalidFeedbackCeiling,
        )?;
        r(
            self.saturation_drive,
            MIN_SATURATION_DRIVE,
            MAX_SATURATION_DRIVE,
            E::InvalidSaturationDrive,
        )?;
        r(self.mix, 0.0, 1.0, E::InvalidMix)?;
        r(self.output_gain, 0.0, MAX_OUTPUT_GAIN, E::InvalidOutputGain)?;
        r(
            self.coeff_smooth_ms,
            0.0,
            MAX_SMOOTH_MS,
            E::InvalidSmoothingTime,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaserTelemetry {
    pub active_stages: usize,
    pub lfo_phase_left_turns: f64,
    pub lfo_phase_right_turns: f64,
    pub center_freq_left_hz: f64,
    pub center_freq_right_hz: f64,
    pub peak_output_level: f64,
    pub peak_feedback_level: f64,
    pub left_guard_gain: f64,
    pub right_guard_gain: f64,
    pub saturation_engaged_samples: u64,
    pub divergence_guard_activations: u64,
}

#[derive(Debug, Clone, Copy)]
struct BiquadAllpassStage {
    c0: f64,
    c1: f64,
    target_c0: f64,
    target_c1: f64,
    z1: f64,
    z2: f64,
}

impl BiquadAllpassStage {
    fn new() -> Self {
        Self {
            c0: 0.0,
            c1: 0.0,
            target_c0: 0.0,
            target_c1: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_target(&mut self, freq_hz: f64, sample_rate_hz: f64, q: f64, immediate: bool) {
        let freq = freq_hz.clamp(MIN_SWEEP_FREQ_HZ, sample_rate_hz * MAX_NYQUIST_RATIO);
        let omega = TAU * freq / sample_rate_hz;
        let alpha = sin_rad(omega) / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.target_c0 = ((1.0 - alpha) * inv_a0).clamp(-0.999_999, 0.999_999);
        self.target_c1 = ((-2.0 * cos_rad(omega)) * inv_a0).clamp(-1.999_998, 1.999_998);
        if immediate {
            self.c0 = self.target_c0;
            self.c1 = self.target_c1;
        }
    }

    fn process(&mut self, input: f64, smooth_coeff: f64) -> f64 {
        self.c0 += (self.target_c0 - self.c0) * smooth_coeff;
        self.c1 += (self.target_c1 - self.c1) * smooth_coeff;
        let x = sanitize_sample(input);
        let y = sanitize_sample(self.c0 * x + self.z1);
        self.z1 = sanitize_sample(self.c1 * x - self.c1 * y + self.z2);
        self.z2 = sanitize_sample(x - self.c0 * y);
        y
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn response_at(&self, freq_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
        let omega = TAU * freq_hz / sample_rate_hz;
        let (cos1, sin1) = (cos_rad(omega), sin_rad(omega));
        let (cos2, sin2) = (cos_rad(2.0 * omega), sin_rad(2.0 * omega));
        let num_re = self.c0 + self.c1 * cos1 + cos2;
        let num_im = -self.c1 * sin1 - sin2;
        let den_re = 1.0 + self.c1 * cos1 + self.c0 * cos2;
        let den_im = -self.c1 * sin1 - self.c0 * sin2;
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq <= 1.0e-30 {
            return (1.0, 0.0);
        }
        let h_re = (num_re * den_re + num_im * den_im) / den_mag_sq;
        let h_im = (num_im * den_re - num_re * den_im) / den_mag_sq;
        (
            sqrt_approx(h_re * h_re + h_im * h_im),
            atan2_approx(h_im, h_re),
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct PhaserChannelState {
    stages: [BiquadAllpassStage; MAX_STAGES],
    dc_prev_x: f64,
    dc_prev_y: f64,
    dc_pole: f64,
    last_wet: f64,
    feedback_env: f64,
    guard_gain: f64,
    center_freq_hz: f64,
}

impl PhaserChannelState {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            stages: [BiquadAllpassStage::new(); MAX_STAGES],
            dc_prev_x: 0.0,
            dc_prev_y: 0.0,
            dc_pole: compute_dc_pole(sample_rate_hz),
            last_wet: 0.0,
            feedback_env: 0.0,
            guard_gain: 1.0,
            center_freq_hz: 1_000.0,
        }
    }

    fn process_dc_blocker(&mut self, input: f64) -> f64 {
        let x = sanitize_sample(input);
        let y = sanitize_sample(x - self.dc_prev_x + self.dc_pole * self.dc_prev_y);
        self.dc_prev_x = x;
        self.dc_prev_y = y;
        y
    }

    fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
        self.dc_prev_x = 0.0;
        self.dc_prev_y = 0.0;
        self.last_wet = 0.0;
        self.feedback_env = 0.0;
        self.guard_gain = 1.0;
    }
}

#[derive(Debug, Clone)]
pub struct BiquadAllpassPhaser {
    config: PhaserConfig,
    left: PhaserChannelState,
    right: PhaserChannelState,
    lfo_phase_turns: f64,
    lfo_phase_inc_turns: f64,
    smooth_coeff: f64,
    env_attack_coeff: f64,
    env_release_coeff: f64,
    log2_freq_span: f64,
    peak_output_level: f64,
    peak_feedback_level: f64,
    saturation_engaged_samples: u64,
    divergence_guard_activations: u64,
}

impl BiquadAllpassPhaser {
    pub fn new(config: PhaserConfig) -> Result<Self, PhaserError> {
        config.validate()?;
        let mut phaser = Self {
            config,
            left: PhaserChannelState::new(config.sample_rate_hz),
            right: PhaserChannelState::new(config.sample_rate_hz),
            lfo_phase_turns: 0.0,
            lfo_phase_inc_turns: 0.0,
            smooth_coeff: 1.0,
            env_attack_coeff: 0.1,
            env_release_coeff: 0.01,
            log2_freq_span: 0.0,
            peak_output_level: 0.0,
            peak_feedback_level: 0.0,
            saturation_engaged_samples: 0,
            divergence_guard_activations: 0,
        };
        phaser.recompute_derived(true);
        Ok(phaser)
    }

    pub fn config(&self) -> &PhaserConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: PhaserConfig) -> Result<(), PhaserError> {
        config.validate()?;
        let sr_changed = (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1.0e-9;
        self.config = config;
        if sr_changed {
            let pole = compute_dc_pole(config.sample_rate_hz);
            self.left.dc_pole = pole;
            self.right.dc_pole = pole;
        }
        self.recompute_derived(sr_changed);
        Ok(())
    }

    fn mutate_config(&mut self, edit: impl FnOnce(&mut PhaserConfig)) -> Result<(), PhaserError> {
        let mut next = self.config;
        edit(&mut next);
        self.update_config(next)
    }

    pub fn set_stages(&mut self, stages: usize) -> Result<(), PhaserError> {
        self.mutate_config(|c| c.stages = stages)
    }

    pub fn set_feedback(&mut self, feedback: f64) -> Result<(), PhaserError> {
        self.mutate_config(|c| c.feedback = feedback)
    }

    pub fn set_cross_feedback(&mut self, cross_feedback: f64) -> Result<(), PhaserError> {
        self.mutate_config(|c| c.cross_feedback = cross_feedback)
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), PhaserError> {
        self.mutate_config(|c| c.mix = mix)
    }

    pub fn set_invert_wet(&mut self, invert_wet: bool) {
        self.config.invert_wet = invert_wet;
    }

    pub fn set_lfo_rate_hz(&mut self, rate_hz: f64) -> Result<(), PhaserError> {
        self.mutate_config(|c| c.lfo_rate_hz = rate_hz)
    }

    pub fn set_lfo_depth(&mut self, depth: f64) -> Result<(), PhaserError> {
        self.mutate_config(|c| c.lfo_depth = depth)
    }

    pub fn set_stereo_phase_offset_deg(&mut self, degrees: f64) -> Result<(), PhaserError> {
        self.mutate_config(|c| c.stereo_phase_offset_deg = degrees)
    }

    pub fn set_frequency_range(&mut self, min_hz: f64, max_hz: f64) -> Result<(), PhaserError> {
        self.mutate_config(|c| {
            c.min_freq_hz = min_hz;
            c.max_freq_hz = max_hz;
        })
    }

    pub fn set_stage_q(&mut self, stage_q: f64) -> Result<(), PhaserError> {
        self.mutate_config(|c| c.stage_q = stage_q)
    }

    pub fn set_lfo_phase(&mut self, phase_turns: f64) -> Result<(), PhaserError> {
        if !phase_turns.is_finite() {
            return Err(PhaserError::InvalidLfoPhase);
        }
        self.lfo_phase_turns = wrap_unit_phase(phase_turns);
        self.update_channel_stage_targets(true);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.lfo_phase_turns = 0.0;
        self.peak_output_level = 0.0;
        self.peak_feedback_level = 0.0;
        self.saturation_engaged_samples = 0;
        self.divergence_guard_activations = 0;
        self.update_channel_stage_targets(true);
    }

    pub fn map_lfo_to_freq_hz(&self, normalized_lfo: f64) -> f64 {
        let u = normalized_lfo.clamp(0.0, 1.0);
        (self.config.min_freq_hz * exp2_approx(u * self.log2_freq_span)).clamp(
            MIN_SWEEP_FREQ_HZ,
            self.config.sample_rate_hz * MAX_NYQUIST_RATIO,
        )
    }

    pub fn process_sample(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        self.update_channel_stage_targets(false);
        let (dry_l, dry_r) = (sanitize_sample(left_in), sanitize_sample(right_in));
        let fb = self.config.feedback;
        let xfb = self.config.cross_feedback;
        let raw_l = fb * self.left.last_wet + xfb * self.right.last_wet;
        let raw_r = fb * self.right.last_wet + xfb * self.left.last_wet;
        let mut sig_l = sanitize_sample(dry_l + self.apply_feedback_protection(false, raw_l));
        let mut sig_r = sanitize_sample(dry_r + self.apply_feedback_protection(true, raw_r));
        for idx in 0..self.config.stages {
            sig_l = self.left.stages[idx].process(sig_l, self.smooth_coeff);
            sig_r = self.right.stages[idx].process(sig_r, self.smooth_coeff);
        }
        self.left.last_wet = sig_l;
        self.right.last_wet = sig_r;
        let wet_gain = if self.config.invert_wet {
            -self.config.mix
        } else {
            self.config.mix
        };
        let dry_gain = 1.0 - self.config.mix;
        let out_l =
            sanitize_sample((dry_l * dry_gain + sig_l * wet_gain) * self.config.output_gain);
        let out_r =
            sanitize_sample((dry_r * dry_gain + sig_r * wet_gain) * self.config.output_gain);
        self.peak_output_level = self.peak_output_level.max(out_l.abs().max(out_r.abs()));
        self.lfo_phase_turns = wrap_unit_phase(self.lfo_phase_turns + self.lfo_phase_inc_turns);
        (out_l, out_r)
    }

    pub fn process_frame(&mut self, frame: StereoFrame) -> StereoFrame {
        let (left, right) = self.process_sample(frame.left, frame.right);
        StereoFrame { left, right }
    }

    pub fn process_mono_sample(&mut self, input: f64) -> f64 {
        self.process_sample(input, input).0
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), PhaserError> {
        if left.len() != right.len() {
            return Err(PhaserError::ChannelLengthMismatch);
        }
        for idx in 0..left.len() {
            (left[idx], right[idx]) = self.process_sample(left[idx], right[idx]);
        }
        Ok(())
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f64]) -> Result<(), PhaserError> {
        for sample in buffer.iter_mut() {
            *sample = self.process_mono_sample(*sample);
        }
        Ok(())
    }

    pub fn process_interleaved(&mut self, interleaved: &mut [f64]) -> Result<(), PhaserError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(PhaserError::OddInterleavedLength);
        }
        let mut idx = 0;
        while idx < interleaved.len() {
            (interleaved[idx], interleaved[idx + 1]) =
                self.process_sample(interleaved[idx], interleaved[idx + 1]);
            idx += 2;
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), PhaserError> {
        if left.len() != right.len() {
            return Err(PhaserError::ChannelLengthMismatch);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_sample(left[idx] as f64, right[idx] as f64);
            left[idx] = out_l as f32;
            right[idx] = out_r as f32;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> PhaserTelemetry {
        PhaserTelemetry {
            active_stages: self.config.stages,
            lfo_phase_left_turns: self.lfo_phase_turns,
            lfo_phase_right_turns: wrap_unit_phase(
                self.lfo_phase_turns + self.config.stereo_phase_offset_deg / 360.0,
            ),
            center_freq_left_hz: self.left.center_freq_hz,
            center_freq_right_hz: self.right.center_freq_hz,
            peak_output_level: self.peak_output_level,
            peak_feedback_level: self.peak_feedback_level,
            left_guard_gain: self.left.guard_gain,
            right_guard_gain: self.right.guard_gain,
            saturation_engaged_samples: self.saturation_engaged_samples,
            divergence_guard_activations: self.divergence_guard_activations,
        }
    }

    pub fn stage_coefficients(
        &self,
        channel_right: bool,
        stage_index: usize,
    ) -> Option<(f64, f64)> {
        if stage_index >= self.config.stages {
            return None;
        }
        let ch = if channel_right {
            &self.right
        } else {
            &self.left
        };
        Some((ch.stages[stage_index].c0, ch.stages[stage_index].c1))
    }

    pub fn cascade_frequency_response(
        &self,
        channel_right: bool,
        freq_hz: f64,
    ) -> Result<(f64, f64), PhaserError> {
        if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > self.config.sample_rate_hz * 0.5 {
            return Err(PhaserError::InvalidAnalysisFrequency);
        }
        let ch = if channel_right {
            &self.right
        } else {
            &self.left
        };
        let (mut total_mag, mut total_phase) = (1.0, 0.0);
        for idx in 0..self.config.stages {
            let (mag, phase) = ch.stages[idx].response_at(freq_hz, self.config.sample_rate_hz);
            total_mag *= mag;
            total_phase += phase;
        }
        Ok((total_mag, total_phase))
    }

    fn recompute_derived(&mut self, immediate_targets: bool) {
        let sr = self.config.sample_rate_hz;
        self.lfo_phase_inc_turns = self.config.lfo_rate_hz / sr;
        self.smooth_coeff = compute_smoothing_coeff(self.config.coeff_smooth_ms, sr);
        self.env_attack_coeff = 1.0 - exp_approx(-TAU * DIVERGENCE_ENV_ATTACK_HZ / sr);
        self.env_release_coeff = 1.0 - exp_approx(-TAU * DIVERGENCE_ENV_RELEASE_HZ / sr);
        let ratio = self.config.max_freq_hz / self.config.min_freq_hz;
        self.log2_freq_span = if ratio > 1.0 {
            ln_approx(ratio) / LN2
        } else {
            0.0
        };
        self.update_channel_stage_targets(immediate_targets);
    }

    fn update_channel_stage_targets(&mut self, immediate: bool) {
        let phase_r =
            wrap_unit_phase(self.lfo_phase_turns + self.config.stereo_phase_offset_deg / 360.0);
        let center_l = self.map_lfo_to_freq_hz(self.evaluate_lfo_unit(self.lfo_phase_turns));
        let center_r = self.map_lfo_to_freq_hz(self.evaluate_lfo_unit(phase_r));
        self.left.center_freq_hz = center_l;
        self.right.center_freq_hz = center_r;
        let (stages, sr, q) = (
            self.config.stages,
            self.config.sample_rate_hz,
            self.config.stage_q,
        );
        let max_freq = sr * MAX_NYQUIST_RATIO;
        let denom = if stages > 1 { (stages - 1) as f64 } else { 1.0 };
        for idx in 0..stages {
            let offset = if stages > 1 {
                (idx as f64 / denom) - 0.5
            } else {
                0.0
            };
            let mult = exp2_approx(offset * self.config.stage_spread_octaves);
            self.left.stages[idx].set_target(
                (center_l * mult).clamp(MIN_SWEEP_FREQ_HZ, max_freq),
                sr,
                q,
                immediate,
            );
            self.right.stages[idx].set_target(
                (center_r * mult).clamp(MIN_SWEEP_FREQ_HZ, max_freq),
                sr,
                q,
                immediate,
            );
        }
    }

    fn evaluate_lfo_unit(&self, phase_turns: f64) -> f64 {
        let bipolar = match self.config.lfo_waveform {
            LfoWaveform::Sine => sin_turns(phase_turns),
            LfoWaveform::Triangle => triangle_turns(phase_turns),
            LfoWaveform::SmoothSquare => {
                tanh_approx(2.5 * sin_turns(phase_turns)) / tanh_approx(2.5)
            }
            LfoWaveform::ExpSine => {
                let s = 0.5 * (sin_turns(phase_turns) + 1.0);
                2.0 * ((exp_approx(2.0 * s) - 1.0) / (exp_approx(2.0) - 1.0)) - 1.0
            }
        };
        (self.config.manual_offset + bipolar * (0.5 * self.config.lfo_depth)).clamp(0.0, 1.0)
    }

    fn apply_feedback_protection(&mut self, channel_right: bool, raw_feedback: f64) -> f64 {
        let (ceiling, drive) = (self.config.feedback_ceiling, self.config.saturation_drive);
        let (attack, release) = (self.env_attack_coeff, self.env_release_coeff);
        let ch = if channel_right {
            &mut self.right
        } else {
            &mut self.left
        };
        let dc_cleaned = ch.process_dc_blocker(raw_feedback);
        let abs_in = dc_cleaned.abs();
        let coeff = if abs_in > ch.feedback_env {
            attack
        } else {
            release
        };
        ch.feedback_env = sanitize_sample(ch.feedback_env + (abs_in - ch.feedback_env) * coeff);
        let threshold = ceiling * 0.85;
        let guard_engaged = ch.feedback_env > threshold;
        let desired_guard = if guard_engaged {
            (threshold / ch.feedback_env).clamp(0.2, 1.0)
        } else {
            1.0
        };
        ch.guard_gain = (ch.guard_gain + (desired_guard - ch.guard_gain) * attack).clamp(0.2, 1.0);
        let scaled = dc_cleaned * ch.guard_gain;
        let saturated = soft_saturate(scaled, ceiling, drive);
        self.peak_feedback_level = self.peak_feedback_level.max(saturated.abs());
        if scaled.abs() > 1.0e-6 && (scaled - saturated).abs() > scaled.abs() * 0.02 {
            self.saturation_engaged_samples = self.saturation_engaged_samples.saturating_add(1);
        }
        if guard_engaged {
            self.divergence_guard_activations = self.divergence_guard_activations.saturating_add(1);
        }
        sanitize_sample(saturated)
    }
}

fn check_range(v: f64, lo: f64, hi: f64, err: PhaserError) -> Result<(), PhaserError> {
    if !v.is_finite() || v < lo || v > hi {
        Err(err)
    } else {
        Ok(())
    }
}

fn compute_dc_pole(sample_rate_hz: f64) -> f64 {
    exp_approx(-TAU * DC_BLOCKER_CUTOFF_HZ / sample_rate_hz).clamp(0.9, 0.999_95)
}

fn compute_smoothing_coeff(smooth_ms: f64, sample_rate_hz: f64) -> f64 {
    let tau = (smooth_ms * 0.001) * sample_rate_hz;
    if smooth_ms <= 0.0 || tau <= 1.0e-6 {
        1.0
    } else {
        (1.0 - exp_approx(-1.0 / tau)).clamp(1.0e-6, 1.0)
    }
}

fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn wrap_unit_phase(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let p = phase - floor_f64(phase);
    if (0.0..1.0).contains(&p) { p } else { 0.0 }
}

fn floor_f64(x: f64) -> f64 {
    let f = (x as i64) as f64;
    if x < f { f - 1.0 } else { f }
}

fn triangle_turns(phase_turns: f64) -> f64 {
    let p = wrap_unit_phase(phase_turns);
    if p < 0.25 {
        4.0 * p
    } else if p < 0.75 {
        2.0 - 4.0 * p
    } else {
        4.0 * p - 4.0
    }
}

fn sin_rad(rad: f64) -> f64 {
    sin_turns(rad / TAU)
}

fn cos_rad(rad: f64) -> f64 {
    sin_turns(rad / TAU + 0.25)
}

fn sin_turns(turns: f64) -> f64 {
    let mut x = wrap_unit_phase(turns) * TAU;
    if x > PI {
        x -= TAU;
    }
    if x > HALF_PI {
        x = PI - x;
    } else if x < -HALF_PI {
        x = -PI - x;
    }
    let x2 = x * x;
    let poly = 1.0
        + x2 * (-1.0 / 6.0
            + x2 * (1.0 / 120.0
                + x2 * (-1.0 / 5_040.0
                    + x2 * (1.0 / 362_880.0
                        + x2 * (-1.0 / 39_916_800.0
                            + x2 * (1.0 / 6_227_020_800.0 + x2 * (-1.0 / 1_307_674_368_000.0)))))));
    (x * poly).clamp(-1.0, 1.0)
}

fn exp2_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return 1.0;
    }
    let clamped = x.clamp(-120.0, 120.0);
    let k = floor_f64(clamped + 0.5) as i32;
    let z = (clamped - (k as f64)) * LN2;
    let poly = 1.0
        + z * (1.0
            + z * (0.5
                + z * (1.0 / 6.0
                    + z * (1.0 / 24.0
                        + z * (1.0 / 120.0
                            + z * (1.0 / 720.0
                                + z * (1.0 / 5_040.0
                                    + z * (1.0 / 40_320.0 + z * (1.0 / 362_880.0)))))))));
    f64::from_bits(((k + 1023) as u64) << 52) * poly
}

fn exp_approx(x: f64) -> f64 {
    exp2_approx(x / LN2)
}

fn ln_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let mut k = (((bits >> 52) & 0x7ff) as i32) - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52));
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let poly = 1.0
        + t2 * (1.0 / 3.0
            + t2 * (1.0 / 5.0
                + t2 * (1.0 / 7.0 + t2 * (1.0 / 9.0 + t2 * (1.0 / 11.0 + t2 * (1.0 / 13.0))))));
    2.0 * t * poly + (k as f64) * LN2
}

fn tanh_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x.abs() >= 18.0 {
        return if x > 0.0 { 1.0 } else { -1.0 };
    }
    let e2x = exp_approx(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn soft_saturate(x: f64, ceiling: f64, drive: f64) -> f64 {
    ceiling * tanh_approx((x * drive) / ceiling)
}

fn sqrt_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let half_exp = ((((x.to_bits() >> 52) & 0x7ff) as i32) - 1023) >> 1;
    let mut guess = f64::from_bits(((half_exp + 1023) as u64) << 52);
    if guess <= 0.0 || !guess.is_finite() {
        guess = 1.0;
    }
    for _ in 0..8 {
        guess = 0.5 * (guess + x / guess);
    }
    guess
}

fn atan_unit(x: f64) -> f64 {
    let ax = x.abs();
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    if ax > 1.0 {
        return sign * (HALF_PI - atan_unit(1.0 / ax));
    }
    let t = ax / (1.0 + sqrt_approx(1.0 + ax * ax));
    let u = t / (1.0 + sqrt_approx(1.0 + t * t));
    let u2 = u * u;
    let poly = 1.0
        + u2 * (-1.0 / 3.0
            + u2 * (1.0 / 5.0
                + u2 * (-1.0 / 7.0 + u2 * (1.0 / 9.0 + u2 * (-1.0 / 11.0 + u2 * (1.0 / 13.0))))));
    sign * 4.0 * u * poly
}

fn atan2_approx(y: f64, x: f64) -> f64 {
    if !x.is_finite() || !y.is_finite() {
        return 0.0;
    }
    if x > 0.0 {
        atan_unit(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_unit(y / x) + PI
    } else if x < 0.0 && y < 0.0 {
        atan_unit(y / x) - PI
    } else if y > 0.0 {
        HALF_PI
    } else if y < 0.0 {
        -HALF_PI
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
