#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MAX_ALLPASS_STAGES: usize = 12;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_CENTER_FREQ_HZ: f64 = 20.0;
const MAX_LFO_RATE_HZ: f64 = 20.0;
const MIN_LFO_RATE_HZ: f64 = 0.01;
const MAX_FEEDBACK_ABS: f64 = 0.98;
const MIN_DAMPING_FREQ_HZ: f64 = 100.0;
const MAX_SWEEP_OCTAVES: f64 = 6.0;
const MIN_SWEEP_OCTAVES: f64 = 0.0;
const LN2_F64: f64 = core::f64::consts::LN_2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PhaserError {
    InvalidSampleRate { value: f64 },
    InvalidCenterFreq { value: f64, max_hz: f64 },
    InvalidMinFreq { value: f64 },
    InvalidMaxFreq { value: f64, max_hz: f64 },
    InvalidFreqRange { min_hz: f64, max_hz: f64 },
    InvalidLfoRate { value: f64 },
    InvalidDepth { value: f64 },
    InvalidStereoPhaseOffset { value: f64 },
    InvalidFeedback { value: f64 },
    InvalidFeedbackLimit { value: f64 },
    InvalidDampingFreq { value: f64, max_hz: f64 },
    InvalidMix { value: f64 },
    InvalidSweepOctaves { value: f64 },
    InvalidOutputTrim { value: f64 },
    InvalidBufferLength { left: usize, right: usize },
    NonFiniteInput { channel: usize, index: usize },
}

impl fmt::Display for PhaserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率超出允许范围（8000 Hz 至 384000 Hz）：{value}")
            }
            Self::InvalidCenterFreq { value, max_hz } => {
                write!(f, "中心频率超出允许范围（20 Hz 至 {max_hz} Hz）：{value}")
            }
            Self::InvalidMinFreq { value } => {
                write!(f, "扫频下限频率无效或非有限值：{value}")
            }
            Self::InvalidMaxFreq { value, max_hz } => {
                write!(f, "扫频上限频率超出允许范围（上限 {max_hz} Hz）：{value}")
            }
            Self::InvalidFreqRange { min_hz, max_hz } => {
                write!(
                    f,
                    "扫频频率范围非法：下限 {min_hz} Hz 不得高于上限 {max_hz} Hz"
                )
            }
            Self::InvalidLfoRate { value } => {
                write!(f, "低频振荡器速率超出允许范围（0.01 Hz 至 20 Hz）：{value}")
            }
            Self::InvalidDepth { value } => {
                write!(f, "调制深度超出允许范围（0.0 至 1.0）：{value}")
            }
            Self::InvalidStereoPhaseOffset { value } => {
                write!(
                    f,
                    "立体声正交相位偏移超出允许范围（-360° 至 360°）：{value}"
                )
            }
            Self::InvalidFeedback { value } => {
                write!(f, "反馈增益超出允许范围（-0.98 至 0.98）：{value}")
            }
            Self::InvalidFeedbackLimit { value } => {
                write!(f, "反馈限幅阈值超出允许范围（0.1 至 4.0）：{value}")
            }
            Self::InvalidDampingFreq { value, max_hz } => {
                write!(
                    f,
                    "反馈阻尼截止频率超出允许范围（100 Hz 至 {max_hz} Hz）：{value}"
                )
            }
            Self::InvalidMix { value } => {
                write!(f, "干湿比混合系数超出允许范围（0.0 至 1.0）：{value}")
            }
            Self::InvalidSweepOctaves { value } => {
                write!(f, "扫频八度跨度超出允许范围（0.0 至 6.0）：{value}")
            }
            Self::InvalidOutputTrim { value } => {
                write!(f, "输出增益微调超出允许范围（0.0 至 2.0）：{value}")
            }
            Self::InvalidBufferLength { left, right } => {
                write!(f, "左右声道缓冲区长度不一致：左声道 {left}，右声道 {right}")
            }
            Self::NonFiniteInput { channel, index } => {
                write!(
                    f,
                    "严格模式下检测到非有限输入样本：声道 {channel}，索引 {index}"
                )
            }
        }
    }
}

impl Error for PhaserError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllpassStageCount {
    Stages2,
    Stages4,
    Stages6,
    Stages8,
    Stages12,
}

impl AllpassStageCount {
    #[inline]
    pub fn as_usize(self) -> usize {
        match self {
            Self::Stages2 => 2,
            Self::Stages4 => 4,
            Self::Stages6 => 6,
            Self::Stages8 => 8,
            Self::Stages12 => 12,
        }
    }

    #[inline]
    pub fn max_theoretical_notches(self) -> usize {
        self.as_usize() / 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulationWaveform {
    Sine,
    Triangle,
    BarberUp,
    BarberDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackLimiterMode {
    SoftTanh,
    CubicSoftClip,
    AlgebraicSigmoid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixPolarity {
    InPhase,
    Inverted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaserPreset {
    SubtleStereo2,
    Classic4Stage,
    DeepNotch6,
    Lush8Stage,
    BarberPoleUp12,
    BarberPoleDown12,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaserConfig {
    pub sample_rate_hz: f64,
    pub stages: AllpassStageCount,
    pub waveform: ModulationWaveform,
    pub center_freq_hz: f64,
    pub min_freq_hz: f64,
    pub max_freq_hz: f64,
    pub sweep_octaves: f64,
    pub lfo_rate_hz: f64,
    pub depth: f64,
    pub stereo_phase_offset_deg: f64,
    pub feedback: f64,
    pub feedback_limit: f64,
    pub limiter_mode: FeedbackLimiterMode,
    pub damping_freq_hz: f64,
    pub mix: f64,
    pub polarity: MixPolarity,
    pub output_trim: f64,
    pub strict_input_check: bool,
}

impl PhaserConfig {
    pub fn new(sample_rate_hz: f64) -> Result<Self, PhaserError> {
        let cfg = Self {
            sample_rate_hz,
            stages: AllpassStageCount::Stages6,
            waveform: ModulationWaveform::Sine,
            center_freq_hz: 650.0,
            min_freq_hz: 180.0,
            max_freq_hz: 2800.0,
            sweep_octaves: 2.0,
            lfo_rate_hz: 0.45,
            depth: 0.78,
            stereo_phase_offset_deg: 90.0,
            feedback: 0.55,
            feedback_limit: 1.0,
            limiter_mode: FeedbackLimiterMode::SoftTanh,
            damping_freq_hz: 4800.0,
            mix: 0.5,
            polarity: MixPolarity::InPhase,
            output_trim: 1.0,
            strict_input_check: false,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn from_preset(preset: PhaserPreset, sample_rate_hz: f64) -> Result<Self, PhaserError> {
        let mut cfg = Self::new(sample_rate_hz)?;
        match preset {
            PhaserPreset::SubtleStereo2 => {
                cfg.stages = AllpassStageCount::Stages2;
                cfg.waveform = ModulationWaveform::Sine;
                cfg.center_freq_hz = 720.0;
                cfg.min_freq_hz = 260.0;
                cfg.max_freq_hz = 2200.0;
                cfg.lfo_rate_hz = 0.25;
                cfg.depth = 0.55;
                cfg.stereo_phase_offset_deg = 90.0;
                cfg.feedback = 0.25;
                cfg.damping_freq_hz = 6000.0;
                cfg.mix = 0.42;
            }
            PhaserPreset::Classic4Stage => {
                cfg.stages = AllpassStageCount::Stages4;
                cfg.waveform = ModulationWaveform::Sine;
                cfg.center_freq_hz = 520.0;
                cfg.min_freq_hz = 160.0;
                cfg.max_freq_hz = 2400.0;
                cfg.lfo_rate_hz = 0.5;
                cfg.depth = 0.85;
                cfg.stereo_phase_offset_deg = 90.0;
                cfg.feedback = 0.52;
                cfg.damping_freq_hz = 4500.0;
                cfg.mix = 0.5;
            }
            PhaserPreset::DeepNotch6 => {
                cfg.stages = AllpassStageCount::Stages6;
                cfg.waveform = ModulationWaveform::Triangle;
                cfg.center_freq_hz = 440.0;
                cfg.min_freq_hz = 120.0;
                cfg.max_freq_hz = 3200.0;
                cfg.lfo_rate_hz = 0.35;
                cfg.depth = 0.9;
                cfg.stereo_phase_offset_deg = 90.0;
                cfg.feedback = 0.72;
                cfg.damping_freq_hz = 3600.0;
                cfg.mix = 0.55;
                cfg.polarity = MixPolarity::Inverted;
            }
            PhaserPreset::Lush8Stage => {
                cfg.stages = AllpassStageCount::Stages8;
                cfg.waveform = ModulationWaveform::Sine;
                cfg.center_freq_hz = 600.0;
                cfg.min_freq_hz = 150.0;
                cfg.max_freq_hz = 3600.0;
                cfg.lfo_rate_hz = 0.28;
                cfg.depth = 0.82;
                cfg.stereo_phase_offset_deg = 90.0;
                cfg.feedback = 0.64;
                cfg.damping_freq_hz = 4200.0;
                cfg.mix = 0.52;
            }
            PhaserPreset::BarberPoleUp12 => {
                cfg.stages = AllpassStageCount::Stages12;
                cfg.waveform = ModulationWaveform::BarberUp;
                cfg.center_freq_hz = 500.0;
                cfg.min_freq_hz = 110.0;
                cfg.max_freq_hz = 4200.0;
                cfg.lfo_rate_hz = 0.22;
                cfg.depth = 0.92;
                cfg.stereo_phase_offset_deg = 90.0;
                cfg.feedback = 0.75;
                cfg.damping_freq_hz = 3800.0;
                cfg.mix = 0.6;
            }
            PhaserPreset::BarberPoleDown12 => {
                cfg.stages = AllpassStageCount::Stages12;
                cfg.waveform = ModulationWaveform::BarberDown;
                cfg.center_freq_hz = 500.0;
                cfg.min_freq_hz = 110.0;
                cfg.max_freq_hz = 4200.0;
                cfg.lfo_rate_hz = 0.22;
                cfg.depth = 0.92;
                cfg.stereo_phase_offset_deg = -90.0;
                cfg.feedback = 0.75;
                cfg.damping_freq_hz = 3800.0;
                cfg.mix = 0.6;
            }
        }
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), PhaserError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(PhaserError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        let nyquist_guard = self.sample_rate_hz * 0.45;
        if !self.center_freq_hz.is_finite()
            || self.center_freq_hz < MIN_CENTER_FREQ_HZ
            || self.center_freq_hz > nyquist_guard
        {
            return Err(PhaserError::InvalidCenterFreq {
                value: self.center_freq_hz,
                max_hz: nyquist_guard,
            });
        }
        if !self.min_freq_hz.is_finite() || self.min_freq_hz < MIN_CENTER_FREQ_HZ {
            return Err(PhaserError::InvalidMinFreq {
                value: self.min_freq_hz,
            });
        }
        if !self.max_freq_hz.is_finite()
            || self.max_freq_hz < MIN_CENTER_FREQ_HZ
            || self.max_freq_hz > nyquist_guard
        {
            return Err(PhaserError::InvalidMaxFreq {
                value: self.max_freq_hz,
                max_hz: nyquist_guard,
            });
        }
        if self.min_freq_hz > self.max_freq_hz {
            return Err(PhaserError::InvalidFreqRange {
                min_hz: self.min_freq_hz,
                max_hz: self.max_freq_hz,
            });
        }
        if !self.sweep_octaves.is_finite()
            || self.sweep_octaves < MIN_SWEEP_OCTAVES
            || self.sweep_octaves > MAX_SWEEP_OCTAVES
        {
            return Err(PhaserError::InvalidSweepOctaves {
                value: self.sweep_octaves,
            });
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < MIN_LFO_RATE_HZ
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(PhaserError::InvalidLfoRate {
                value: self.lfo_rate_hz,
            });
        }
        if !self.depth.is_finite() || self.depth < 0.0 || self.depth > 1.0 {
            return Err(PhaserError::InvalidDepth { value: self.depth });
        }
        if !self.stereo_phase_offset_deg.is_finite()
            || self.stereo_phase_offset_deg < -360.0
            || self.stereo_phase_offset_deg > 360.0
        {
            return Err(PhaserError::InvalidStereoPhaseOffset {
                value: self.stereo_phase_offset_deg,
            });
        }
        if !self.feedback.is_finite()
            || self.feedback < -MAX_FEEDBACK_ABS
            || self.feedback > MAX_FEEDBACK_ABS
        {
            return Err(PhaserError::InvalidFeedback {
                value: self.feedback,
            });
        }
        if !self.feedback_limit.is_finite()
            || self.feedback_limit < 0.1
            || self.feedback_limit > 4.0
        {
            return Err(PhaserError::InvalidFeedbackLimit {
                value: self.feedback_limit,
            });
        }
        if !self.damping_freq_hz.is_finite()
            || self.damping_freq_hz < MIN_DAMPING_FREQ_HZ
            || self.damping_freq_hz > nyquist_guard
        {
            return Err(PhaserError::InvalidDampingFreq {
                value: self.damping_freq_hz,
                max_hz: nyquist_guard,
            });
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(PhaserError::InvalidMix { value: self.mix });
        }
        if !self.output_trim.is_finite() || self.output_trim < 0.0 || self.output_trim > 2.0 {
            return Err(PhaserError::InvalidOutputTrim {
                value: self.output_trim,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaserTelemetry {
    pub processed_frames: u64,
    pub sanitized_samples: u64,
    pub peak_left: f64,
    pub peak_right: f64,
    pub peak_feedback: f64,
    pub lfo_phase_left: f64,
    pub lfo_phase_right: f64,
    pub last_cutoff_left_hz: f64,
    pub last_cutoff_right_hz: f64,
}

impl Default for PhaserTelemetry {
    fn default() -> Self {
        Self {
            processed_frames: 0,
            sanitized_samples: 0,
            peak_left: 0.0,
            peak_right: 0.0,
            peak_feedback: 0.0,
            lfo_phase_left: 0.0,
            lfo_phase_right: 0.0,
            last_cutoff_left_hz: 0.0,
            last_cutoff_right_hz: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencyResponsePoint {
    pub freq_hz: f64,
    pub phase_rad: f64,
    pub magnitude_linear: f64,
    pub magnitude_db: f64,
}

#[derive(Debug, Clone, Copy)]
struct FirstOrderAllpass {
    x1: f64,
    y1: f64,
}

impl FirstOrderAllpass {
    fn new() -> Self {
        Self { x1: 0.0, y1: 0.0 }
    }

    #[inline]
    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, coeff: f64) -> f64 {
        let output = flush_denormal(coeff * (input - self.y1) + self.x1);
        self.x1 = flush_denormal(input);
        self.y1 = flush_denormal(output);
        output
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpass {
    state: f64,
}

impl OnePoleLowpass {
    fn new() -> Self {
        Self { state: 0.0 }
    }

    #[inline]
    fn reset(&mut self) {
        self.state = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, alpha: f64) -> f64 {
        let next = self.state + alpha * (input - self.state);
        self.state = flush_denormal(next);
        self.state
    }
}

#[derive(Debug, Clone, Copy)]
struct PhaserChannelPath {
    stages: [FirstOrderAllpass; MAX_ALLPASS_STAGES],
    damping_lp: OnePoleLowpass,
    feedback_state: f64,
    last_cutoff_hz: f64,
}

impl PhaserChannelPath {
    fn new() -> Self {
        Self {
            stages: [FirstOrderAllpass::new(); MAX_ALLPASS_STAGES],
            damping_lp: OnePoleLowpass::new(),
            feedback_state: 0.0,
            last_cutoff_hz: 650.0,
        }
    }

    fn reset(&mut self) {
        let mut idx = 0;
        while idx < MAX_ALLPASS_STAGES {
            self.stages[idx].reset();
            idx += 1;
        }
        self.damping_lp.reset();
        self.feedback_state = 0.0;
    }

    #[inline]
    fn process_sample(
        &mut self,
        dry: f64,
        cutoff_hz: f64,
        sample_rate_hz: f64,
        stage_count: usize,
        feedback: f64,
        feedback_limit: f64,
        limiter_mode: FeedbackLimiterMode,
        damping_alpha: f64,
        mix: f64,
        polarity: MixPolarity,
        output_trim: f64,
    ) -> (f64, f64) {
        self.last_cutoff_hz = cutoff_hz;
        let coeff = allpass_coeff_from_cutoff(cutoff_hz, sample_rate_hz);
        let damped = self.damping_lp.process(self.feedback_state, damping_alpha);
        let limited_fb = apply_feedback_limiter(damped * feedback, feedback_limit, limiter_mode);
        let mut signal = dry + limited_fb;
        let mut idx = 0;
        while idx < stage_count {
            signal = self.stages[idx].process(signal, coeff);
            idx += 1;
        }
        self.feedback_state = flush_denormal(signal);
        let signed_wet = match polarity {
            MixPolarity::InPhase => signal,
            MixPolarity::Inverted => -signal,
        };
        let mixed = dry * (1.0 - mix) + signed_wet * mix;
        let out = flush_denormal(mixed * output_trim);
        (out, abs_f64(limited_fb))
    }
}

#[derive(Debug, Clone)]
pub struct BarberDualQuadraturePhaser {
    config: PhaserConfig,
    left: PhaserChannelPath,
    right: PhaserChannelPath,
    phase: f64,
    phase_inc: f64,
    damping_alpha: f64,
    stereo_offset_cycles: f64,
    telemetry: PhaserTelemetry,
}

impl BarberDualQuadraturePhaser {
    pub fn new(config: PhaserConfig) -> Result<Self, PhaserError> {
        config.validate()?;
        let mut instance = Self {
            config,
            left: PhaserChannelPath::new(),
            right: PhaserChannelPath::new(),
            phase: 0.0,
            phase_inc: 0.0,
            damping_alpha: 0.0,
            stereo_offset_cycles: 0.0,
            telemetry: PhaserTelemetry::default(),
        };
        instance.recompute_derived();
        Ok(instance)
    }

    pub fn from_preset(preset: PhaserPreset, sample_rate_hz: f64) -> Result<Self, PhaserError> {
        let config = PhaserConfig::from_preset(preset, sample_rate_hz)?;
        Self::new(config)
    }

    #[inline]
    pub fn config(&self) -> &PhaserConfig {
        &self.config
    }

    #[inline]
    pub fn telemetry(&self) -> PhaserTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.phase = 0.0;
        self.telemetry = PhaserTelemetry::default();
    }

    pub fn set_config(&mut self, config: PhaserConfig) -> Result<(), PhaserError> {
        config.validate()?;
        self.config = config;
        self.recompute_derived();
        Ok(())
    }

    pub fn set_lfo_rate_hz(&mut self, lfo_rate_hz: f64) -> Result<(), PhaserError> {
        if !lfo_rate_hz.is_finite()
            || lfo_rate_hz < MIN_LFO_RATE_HZ
            || lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(PhaserError::InvalidLfoRate { value: lfo_rate_hz });
        }
        self.config.lfo_rate_hz = lfo_rate_hz;
        self.recompute_derived();
        Ok(())
    }

    pub fn set_feedback(&mut self, feedback: f64) -> Result<(), PhaserError> {
        if !feedback.is_finite() || feedback < -MAX_FEEDBACK_ABS || feedback > MAX_FEEDBACK_ABS {
            return Err(PhaserError::InvalidFeedback { value: feedback });
        }
        self.config.feedback = feedback;
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), PhaserError> {
        if !mix.is_finite() || mix < 0.0 || mix > 1.0 {
            return Err(PhaserError::InvalidMix { value: mix });
        }
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_depth(&mut self, depth: f64) -> Result<(), PhaserError> {
        if !depth.is_finite() || depth < 0.0 || depth > 1.0 {
            return Err(PhaserError::InvalidDepth { value: depth });
        }
        self.config.depth = depth;
        Ok(())
    }

    pub fn set_stereo_phase_offset_deg(&mut self, offset_deg: f64) -> Result<(), PhaserError> {
        if !offset_deg.is_finite() || offset_deg < -360.0 || offset_deg > 360.0 {
            return Err(PhaserError::InvalidStereoPhaseOffset { value: offset_deg });
        }
        self.config.stereo_phase_offset_deg = offset_deg;
        self.recompute_derived();
        Ok(())
    }

    pub fn set_stages(&mut self, stages: AllpassStageCount) {
        self.config.stages = stages;
    }

    pub fn set_damping_freq_hz(&mut self, damping_freq_hz: f64) -> Result<(), PhaserError> {
        let nyquist_guard = self.config.sample_rate_hz * 0.45;
        if !damping_freq_hz.is_finite()
            || damping_freq_hz < MIN_DAMPING_FREQ_HZ
            || damping_freq_hz > nyquist_guard
        {
            return Err(PhaserError::InvalidDampingFreq {
                value: damping_freq_hz,
                max_hz: nyquist_guard,
            });
        }
        self.config.damping_freq_hz = damping_freq_hz;
        self.recompute_derived();
        Ok(())
    }

    pub fn process_stereo_frame(
        &mut self,
        in_left: f64,
        in_right: f64,
    ) -> Result<(f64, f64), PhaserError> {
        let dry_left = self.sanitize_input(in_left, 0, self.telemetry.processed_frames as usize)?;
        let dry_right =
            self.sanitize_input(in_right, 1, self.telemetry.processed_frames as usize)?;

        let phase_l = wrap_phase_01(self.phase);
        let phase_r = wrap_phase_01(self.phase + self.stereo_offset_cycles);

        let mod_l = evaluate_lfo(self.config.waveform, phase_l);
        let mod_r = evaluate_lfo(self.config.waveform, phase_r);

        let cutoff_l = map_modulation_to_cutoff(
            mod_l,
            self.config.depth,
            self.config.min_freq_hz,
            self.config.max_freq_hz,
            self.config.sample_rate_hz,
        );
        let cutoff_r = map_modulation_to_cutoff(
            mod_r,
            self.config.depth,
            self.config.min_freq_hz,
            self.config.max_freq_hz,
            self.config.sample_rate_hz,
        );

        let stage_count = self.config.stages.as_usize();
        let (out_l, fb_l) = self.left.process_sample(
            dry_left,
            cutoff_l,
            self.config.sample_rate_hz,
            stage_count,
            self.config.feedback,
            self.config.feedback_limit,
            self.config.limiter_mode,
            self.damping_alpha,
            self.config.mix,
            self.config.polarity,
            self.config.output_trim,
        );
        let (out_r, fb_r) = self.right.process_sample(
            dry_right,
            cutoff_r,
            self.config.sample_rate_hz,
            stage_count,
            self.config.feedback,
            self.config.feedback_limit,
            self.config.limiter_mode,
            self.damping_alpha,
            self.config.mix,
            self.config.polarity,
            self.config.output_trim,
        );

        self.phase = wrap_phase_01(self.phase + self.phase_inc);
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        self.telemetry.lfo_phase_left = phase_l;
        self.telemetry.lfo_phase_right = phase_r;
        self.telemetry.last_cutoff_left_hz = cutoff_l;
        self.telemetry.last_cutoff_right_hz = cutoff_r;

        let abs_l = abs_f64(out_l);
        let abs_r = abs_f64(out_r);
        let abs_fb = max_f64(fb_l, fb_r);
        if abs_l > self.telemetry.peak_left {
            self.telemetry.peak_left = abs_l;
        }
        if abs_r > self.telemetry.peak_right {
            self.telemetry.peak_right = abs_r;
        }
        if abs_fb > self.telemetry.peak_feedback {
            self.telemetry.peak_feedback = abs_fb;
        }

        Ok((out_l, out_r))
    }

    pub fn process_mono_sample(&mut self, input: f64) -> Result<f64, PhaserError> {
        let (out_l, _out_r) = self.process_stereo_frame(input, input)?;
        Ok(out_l)
    }

    pub fn process_stereo_planar(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), PhaserError> {
        if left.len() != right.len() {
            return Err(PhaserError::InvalidBufferLength {
                left: left.len(),
                right: right.len(),
            });
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_stereo_frame(left[idx], right[idx])?;
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_stereo_interleaved(&mut self, buffer: &mut [f64]) -> Result<(), PhaserError> {
        if buffer.len() % 2 != 0 {
            return Err(PhaserError::InvalidBufferLength {
                left: buffer.len(),
                right: 0,
            });
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (out_l, out_r) = self.process_stereo_frame(buffer[idx], buffer[idx + 1])?;
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }

    pub fn current_response_at(&self, freq_hz: f64, right_channel: bool) -> FrequencyResponsePoint {
        let cutoff = if right_channel {
            self.right.last_cutoff_hz
        } else {
            self.left.last_cutoff_hz
        };
        let coeff = allpass_coeff_from_cutoff(cutoff, self.config.sample_rate_hz);
        let stage_count = self.config.stages.as_usize();
        let phase_single = allpass_stage_phase_rad(freq_hz, self.config.sample_rate_hz, coeff);
        let total_phase = phase_single * (stage_count as f64);
        let (re_ap, im_ap) = (cos_f64(total_phase), sin_f64(total_phase));
        let signed = match self.config.polarity {
            MixPolarity::InPhase => 1.0,
            MixPolarity::Inverted => -1.0,
        };
        let fb = self.config.feedback;
        let denom_re = 1.0 - fb * re_ap;
        let denom_im = -fb * im_ap;
        let denom_mag_sq = max_f64(denom_re * denom_re + denom_im * denom_im, 1.0e-18);
        let wet_re = (re_ap * denom_re + im_ap * denom_im) / denom_mag_sq;
        let wet_im = (im_ap * denom_re - re_ap * denom_im) / denom_mag_sq;
        let mix = self.config.mix;
        let h_re = (1.0 - mix) + mix * signed * wet_re;
        let h_im = mix * signed * wet_im;
        let mag = sqrt_f64(h_re * h_re + h_im * h_im) * self.config.output_trim;
        let mag_db = if mag > 1.0e-12 {
            20.0 * log10_f64(mag)
        } else {
            -240.0
        };
        FrequencyResponsePoint {
            freq_hz,
            phase_rad: total_phase,
            magnitude_linear: mag,
            magnitude_db: mag_db,
        }
    }

    fn recompute_derived(&mut self) {
        self.phase_inc = self.config.lfo_rate_hz / self.config.sample_rate_hz;
        self.stereo_offset_cycles = self.config.stereo_phase_offset_deg / 360.0;
        let omega = TAU_F64 * self.config.damping_freq_hz / self.config.sample_rate_hz;
        self.damping_alpha = clamp_f64(1.0 - exp_f64(-omega), 0.001, 1.0);
    }

    #[inline]
    fn sanitize_input(
        &mut self,
        value: f64,
        channel: usize,
        index: usize,
    ) -> Result<f64, PhaserError> {
        if value.is_finite() {
            Ok(flush_denormal(value))
        } else if self.config.strict_input_check {
            Err(PhaserError::NonFiniteInput { channel, index })
        } else {
            self.telemetry.sanitized_samples = self.telemetry.sanitized_samples.saturating_add(1);
            Ok(0.0)
        }
    }
}

#[inline]
pub fn allpass_coeff_from_cutoff(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let clamped_sr = max_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ);
    let nyquist_guard = clamped_sr * 0.45;
    let clamped_fc = clamp_f64(cutoff_hz, 1.0, nyquist_guard);
    let w = PI_F64 * clamped_fc / clamped_sr;
    let t = tan_f64(w);
    clamp_f64((t - 1.0) / (t + 1.0), -0.99999, 0.99999)
}

#[inline]
pub fn allpass_stage_phase_rad(freq_hz: f64, sample_rate_hz: f64, coeff: f64) -> f64 {
    let w = TAU_F64 * clamp_f64(freq_hz, 0.0, sample_rate_hz * 0.5) / max_f64(sample_rate_hz, 1.0);
    let cw = cos_f64(w);
    let sw = sin_f64(w);
    let num_re = coeff + cw;
    let num_im = -sw;
    let den_re = 1.0 + coeff * cw;
    let den_im = -coeff * sw;
    let re = num_re * den_re + num_im * den_im;
    let im = num_im * den_re - num_re * den_im;
    atan2_f64(im, re)
}

#[inline]
pub fn apply_feedback_limiter(value: f64, limit: f64, mode: FeedbackLimiterMode) -> f64 {
    let safe_limit = max_f64(limit, 0.1);
    let normalized = value / safe_limit;
    let shaped = match mode {
        FeedbackLimiterMode::SoftTanh => tanh_f64(normalized),
        FeedbackLimiterMode::CubicSoftClip => {
            let x = clamp_f64(normalized, -1.5, 1.5);
            x - (x * x * x) / 6.75
        }
        FeedbackLimiterMode::AlgebraicSigmoid => normalized / (1.0 + abs_f64(normalized)),
    };
    flush_denormal(shaped * safe_limit)
}

#[inline]
pub fn evaluate_lfo(waveform: ModulationWaveform, phase_01: f64) -> f64 {
    let p = wrap_phase_01(phase_01);
    match waveform {
        ModulationWaveform::Sine => 0.5 + 0.5 * sin_f64(TAU_F64 * p),
        ModulationWaveform::Triangle => {
            if p < 0.5 {
                p * 2.0
            } else {
                2.0 - p * 2.0
            }
        }
        ModulationWaveform::BarberUp => p,
        ModulationWaveform::BarberDown => 1.0 - p,
    }
}

#[inline]
pub fn map_modulation_to_cutoff(
    mod_01: f64,
    depth: f64,
    min_freq_hz: f64,
    max_freq_hz: f64,
    sample_rate_hz: f64,
) -> f64 {
    let nyquist_guard = sample_rate_hz * 0.45;
    let lo = clamp_f64(min_freq_hz, MIN_CENTER_FREQ_HZ, nyquist_guard);
    let hi = clamp_f64(max_freq_hz, lo, nyquist_guard);
    let effective = 0.5 + (clamp_f64(mod_01, 0.0, 1.0) - 0.5) * clamp_f64(depth, 0.0, 1.0);
    let ratio = hi / lo;
    let fc = lo * exp_f64(effective * ln_f64(ratio));
    clamp_f64(fc, lo, hi)
}

#[inline]
fn wrap_phase_01(phase: f64) -> f64 {
    let floored = floor_f64(phase);
    let wrapped = phase - floored;
    if wrapped >= 1.0 {
        0.0
    } else if wrapped < 0.0 {
        wrapped + 1.0
    } else {
        wrapped
    }
}

#[inline]
fn flush_denormal(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    let truncated = x as i64;
    let as_f = truncated as f64;
    if x < as_f { as_f - 1.0 } else { as_f }
}

#[inline]
fn sin_f64(x: f64) -> f64 {
    let mut y = x - floor_f64((x + PI_F64) / TAU_F64) * TAU_F64;
    if y > core::f64::consts::FRAC_PI_2 {
        y = PI_F64 - y;
    } else if y < -core::f64::consts::FRAC_PI_2 {
        y = -PI_F64 - y;
    }
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut n = 1;
    while n <= 9 {
        let denom = ((2 * n) * (2 * n + 1)) as f64;
        term = -term * y2 / denom;
        sum += term;
        n += 1;
    }
    sum
}

#[inline]
fn cos_f64(x: f64) -> f64 {
    sin_f64(x + core::f64::consts::FRAC_PI_2)
}

#[inline]
fn tan_f64(x: f64) -> f64 {
    let s = sin_f64(x);
    let c = cos_f64(x);
    if abs_f64(c) < 1.0e-12 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

#[inline]
fn exp_f64(x: f64) -> f64 {
    if x > 700.0 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    if x < -700.0 {
        return 0.0;
    }
    let k = floor_f64(x / LN2_F64 + 0.5) as i32;
    let r = x - (k as f64) * LN2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 18 {
        term = term * r / (n as f64);
        sum += term;
        n += 1;
    }
    scale_pow2(sum, k)
}

#[inline]
fn scale_pow2(mut value: f64, exp: i32) -> f64 {
    let mut e = exp;
    while e > 0 {
        value *= 2.0;
        e -= 1;
    }
    while e < 0 {
        value *= 0.5;
        e += 1;
    }
    value
}

#[inline]
fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return -700.0;
    }
    let mut m = x;
    let mut k = 0i32;
    while m >= 2.0 {
        m *= 0.5;
        k += 1;
    }
    while m < 0.5 {
        m *= 2.0;
        k -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow_t = t;
    let mut sum = 0.0;
    let mut n = 1;
    while n <= 23 {
        sum += pow_t / (n as f64);
        pow_t *= t2;
        n += 2;
    }
    2.0 * sum + (k as f64) * LN2_F64
}

#[inline]
fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / core::f64::consts::LN_10
}

#[inline]
fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

#[inline]
fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 24 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

#[inline]
fn atan_approx(x: f64) -> f64 {
    let ax = abs_f64(x);
    let (v, flip) = if ax > 1.0 {
        (1.0 / ax, true)
    } else {
        (ax, false)
    };
    let v2 = v * v;
    let res = if v > 0.41421356237309503 {
        let u = (v - 1.0) / (v + 1.0);
        let u2 = u * u;
        let mut term = u;
        let mut sum = u;
        let mut k = 1;
        while k <= 9 {
            term = -term * u2;
            sum += term / ((2 * k + 1) as f64);
            k += 1;
        }
        core::f64::consts::FRAC_PI_4 + sum
    } else {
        let mut term = v;
        let mut sum = v;
        let mut k = 1;
        while k <= 9 {
            term = -term * v2;
            sum += term / ((2 * k + 1) as f64);
            k += 1;
        }
        sum
    };
    let mag = if flip {
        core::f64::consts::FRAC_PI_2 - res
    } else {
        res
    };
    if x < 0.0 { -mag } else { mag }
}

#[inline]
fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_approx(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            atan_approx(y / x) + PI_F64
        } else {
            atan_approx(y / x) - PI_F64
        }
    } else if y > 0.0 {
        core::f64::consts::FRAC_PI_2
    } else if y < 0.0 {
        -core::f64::consts::FRAC_PI_2
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
