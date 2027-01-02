#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4: f64 = core::f64::consts::FRAC_PI_4;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const SQRT_2: f64 = core::f64::consts::SQRT_2;
const FRAC_1_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;

const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 768_000.0;
const MIN_CUTOFF_HZ: f64 = 5.0;
const NYQUIST_SAFETY_RATIO: f64 = 0.49;
const MIN_Q: f64 = 0.1;
const MAX_Q: f64 = 40.0;
const MAX_SMOOTHING_MS: f64 = 5_000.0;
const MIN_OUTPUT_GAIN_DB: f64 = -60.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const MAX_DRIVE: f64 = 12.0;
const MAX_STEREO_OFFSET_SEMITONES: f64 = 24.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const SMOOTHER_SETTLE_EPS: f64 = 1.0e-9;
const MIN_LINEAR_FLOOR: f64 = 1.0e-12;
const MAX_TAN_ARG: f64 = 1.565;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvfMorphError {
    InvalidSampleRate,
    InvalidCutoffHz,
    InvalidResonanceQ,
    InvalidMorphPosition,
    InvalidNotchDepth,
    InvalidSmoothingTimeMs,
    InvalidMix,
    InvalidOutputGainDb,
    InvalidDrive,
    InvalidStereoOffsetSemitones,
    InvalidChannelCount,
    BufferLengthMismatch,
    NonFiniteInput,
}

impl fmt::Display for SvfMorphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于八千至七十六万八千赫兹范围",
            Self::InvalidCutoffHz => "截止频率必须为有限正数且位于五赫兹至奈奎斯特安全上限之间",
            Self::InvalidResonanceQ => "品质因数必须为有限正数且处于零点一至四十范围",
            Self::InvalidMorphPosition => "形变位置必须为有限数值且处于零至一范围",
            Self::InvalidNotchDepth => "陷波深度必须为有限数值且处于零至一范围",
            Self::InvalidSmoothingTimeMs => "平滑时间必须为有限非负数且不超过五千毫秒",
            Self::InvalidMix => "干湿比必须为有限数值且处于零至一范围",
            Self::InvalidOutputGainDb => "输出增益必须为有限数值且处于负六十至二十四分贝范围",
            Self::InvalidDrive => "饱和驱动量必须为有限非负数且不超过十二",
            Self::InvalidStereoOffsetSemitones => {
                "立体声频率偏移必须为有限数值且处于正负二十四半音范围"
            }
            Self::InvalidChannelCount => "声道数量必须为一或二",
            Self::BufferLengthMismatch => "左右声道或输入输出缓冲区长度不一致",
            Self::NonFiniteInput => "输入音频样本包含非有限数值",
        };
        f.write_str(msg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MorphCurveMode {
    NotchToBandpass,
    LowpassNotchHighpass,
    LowpassBandpassHighpass,
    FullCycleLpNotchHpBp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MorphBlendLaw {
    Linear,
    EqualPower,
    CosineSmooth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterSlope {
    Db12,
    Db24,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoTopology {
    StereoLinked,
    MidOnly,
    SideOnly,
    MidSideLinked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvfMorphPreset {
    SurgicalNotch,
    VocalFormantBandpass,
    NotchBandpassHybrid,
    WarmAnalogSweep,
    MidSidePresenceMorph,
    FullCycleDualStage,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MorphWeights {
    pub m0: f64,
    pub m1: f64,
    pub m2: f64,
}

impl MorphWeights {
    pub fn zero() -> Self {
        Self {
            m0: 0.0,
            m1: 0.0,
            m2: 0.0,
        }
    }

    pub fn lowpass() -> Self {
        Self {
            m0: 0.0,
            m1: 0.0,
            m2: 1.0,
        }
    }

    pub fn bandpass_unity(k: f64) -> Self {
        Self {
            m0: 0.0,
            m1: k,
            m2: 0.0,
        }
    }

    pub fn highpass(k: f64) -> Self {
        Self {
            m0: 1.0,
            m1: -k,
            m2: -1.0,
        }
    }

    pub fn notch(k: f64, depth: f64) -> Self {
        Self {
            m0: 1.0,
            m1: -depth * k,
            m2: 0.0,
        }
    }

    pub fn allpass(k: f64) -> Self {
        Self {
            m0: 1.0,
            m1: -2.0 * k,
            m2: 0.0,
        }
    }

    pub fn blend(a: Self, b: Self, weight_a: f64, weight_b: f64) -> Self {
        Self {
            m0: a.m0 * weight_a + b.m0 * weight_b,
            m1: a.m1 * weight_a + b.m1 * weight_b,
            m2: a.m2 * weight_a + b.m2 * weight_b,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvfMorphConfig {
    pub sample_rate: f64,
    pub cutoff_hz: f64,
    pub resonance_q: f64,
    pub morph: f64,
    pub notch_depth: f64,
    pub morph_mode: MorphCurveMode,
    pub blend_law: MorphBlendLaw,
    pub slope: FilterSlope,
    pub stereo_topology: StereoTopology,
    pub smoothing_time_ms: f64,
    pub mix: f64,
    pub output_gain_db: f64,
    pub drive: f64,
    pub stereo_offset_semitones: f64,
    pub bypass: bool,
}

impl SvfMorphConfig {
    pub fn default_with_sample_rate(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            cutoff_hz: 1_000.0,
            resonance_q: FRAC_1_SQRT_2,
            morph: 0.0,
            notch_depth: 1.0,
            morph_mode: MorphCurveMode::NotchToBandpass,
            blend_law: MorphBlendLaw::EqualPower,
            slope: FilterSlope::Db12,
            stereo_topology: StereoTopology::StereoLinked,
            smoothing_time_ms: 12.0,
            mix: 1.0,
            output_gain_db: 0.0,
            drive: 0.0,
            stereo_offset_semitones: 0.0,
            bypass: false,
        }
    }

    pub fn from_preset(sample_rate: f64, preset: SvfMorphPreset) -> Self {
        let mut cfg = Self::default_with_sample_rate(sample_rate);
        match preset {
            SvfMorphPreset::SurgicalNotch => {
                cfg.cutoff_hz = 1_200.0;
                cfg.resonance_q = 8.0;
                cfg.morph = 0.0;
                cfg.notch_depth = 1.0;
                cfg.morph_mode = MorphCurveMode::NotchToBandpass;
                cfg.blend_law = MorphBlendLaw::Linear;
                cfg.slope = FilterSlope::Db12;
                cfg.smoothing_time_ms = 8.0;
            }
            SvfMorphPreset::VocalFormantBandpass => {
                cfg.cutoff_hz = 1_800.0;
                cfg.resonance_q = 3.2;
                cfg.morph = 1.0;
                cfg.notch_depth = 1.0;
                cfg.morph_mode = MorphCurveMode::NotchToBandpass;
                cfg.blend_law = MorphBlendLaw::EqualPower;
                cfg.slope = FilterSlope::Db12;
                cfg.smoothing_time_ms = 15.0;
            }
            SvfMorphPreset::NotchBandpassHybrid => {
                cfg.cutoff_hz = 950.0;
                cfg.resonance_q = 2.4;
                cfg.morph = 0.5;
                cfg.notch_depth = 0.85;
                cfg.morph_mode = MorphCurveMode::NotchToBandpass;
                cfg.blend_law = MorphBlendLaw::EqualPower;
                cfg.slope = FilterSlope::Db12;
                cfg.smoothing_time_ms = 15.0;
            }
            SvfMorphPreset::WarmAnalogSweep => {
                cfg.cutoff_hz = 680.0;
                cfg.resonance_q = 2.0;
                cfg.morph = 0.25;
                cfg.notch_depth = 0.9;
                cfg.morph_mode = MorphCurveMode::LowpassNotchHighpass;
                cfg.blend_law = MorphBlendLaw::CosineSmooth;
                cfg.slope = FilterSlope::Db24;
                cfg.drive = 1.8;
                cfg.smoothing_time_ms = 20.0;
            }
            SvfMorphPreset::MidSidePresenceMorph => {
                cfg.cutoff_hz = 3_200.0;
                cfg.resonance_q = 1.8;
                cfg.morph = 0.65;
                cfg.notch_depth = 0.8;
                cfg.morph_mode = MorphCurveMode::NotchToBandpass;
                cfg.blend_law = MorphBlendLaw::EqualPower;
                cfg.stereo_topology = StereoTopology::SideOnly;
                cfg.stereo_offset_semitones = 1.5;
                cfg.mix = 0.75;
            }
            SvfMorphPreset::FullCycleDualStage => {
                cfg.cutoff_hz = 1_400.0;
                cfg.resonance_q = 1.6;
                cfg.morph = 0.35;
                cfg.notch_depth = 1.0;
                cfg.morph_mode = MorphCurveMode::FullCycleLpNotchHpBp;
                cfg.blend_law = MorphBlendLaw::CosineSmooth;
                cfg.slope = FilterSlope::Db24;
                cfg.smoothing_time_ms = 18.0;
            }
        }
        cfg
    }

    pub fn validate(&self) -> Result<(), SvfMorphError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(SvfMorphError::InvalidSampleRate);
        }
        let max_cutoff = self.sample_rate * NYQUIST_SAFETY_RATIO;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > max_cutoff
        {
            return Err(SvfMorphError::InvalidCutoffHz);
        }
        if !self.resonance_q.is_finite() || self.resonance_q < MIN_Q || self.resonance_q > MAX_Q {
            return Err(SvfMorphError::InvalidResonanceQ);
        }
        if !self.morph.is_finite() || self.morph < 0.0 || self.morph > 1.0 {
            return Err(SvfMorphError::InvalidMorphPosition);
        }
        if !self.notch_depth.is_finite() || self.notch_depth < 0.0 || self.notch_depth > 1.0 {
            return Err(SvfMorphError::InvalidNotchDepth);
        }
        if !self.smoothing_time_ms.is_finite()
            || self.smoothing_time_ms < 0.0
            || self.smoothing_time_ms > MAX_SMOOTHING_MS
        {
            return Err(SvfMorphError::InvalidSmoothingTimeMs);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(SvfMorphError::InvalidMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(SvfMorphError::InvalidOutputGainDb);
        }
        if !self.drive.is_finite() || self.drive < 0.0 || self.drive > MAX_DRIVE {
            return Err(SvfMorphError::InvalidDrive);
        }
        if !self.stereo_offset_semitones.is_finite()
            || abs_f64(self.stereo_offset_semitones) > MAX_STEREO_OFFSET_SEMITONES
        {
            return Err(SvfMorphError::InvalidStereoOffsetSemitones);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvfCoefficients {
    pub g: f64,
    pub k: f64,
    pub a1: f64,
    pub a2: f64,
    pub a3: f64,
    pub weights: MorphWeights,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencyResponsePoint {
    pub frequency_hz: f64,
    pub magnitude_linear: f64,
    pub magnitude_db: f64,
    pub phase_rad: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvfMorphTelemetry {
    pub input_peak_linear: f64,
    pub output_peak_linear: f64,
    pub bandpass_peak_linear: f64,
    pub active_cutoff_hz: f64,
    pub active_resonance_q: f64,
    pub active_morph: f64,
    pub active_notch_depth: f64,
    pub smoothing_active: bool,
    pub processed_frames: u64,
    pub non_finite_input_count: u64,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, sample_rate: f64, time_ms: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: compute_smoothing_coeff(sample_rate, time_ms),
        }
    }

    fn set_time_ms(&mut self, sample_rate: f64, time_ms: f64) {
        self.coeff = compute_smoothing_coeff(sample_rate, time_ms);
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self) {
        self.current = self.target;
    }

    fn is_settled(&self) -> bool {
        abs_f64(self.target - self.current) <= SMOOTHER_SETTLE_EPS
    }

    fn next(&mut self) -> f64 {
        let diff = self.target - self.current;
        if abs_f64(diff) <= SMOOTHER_SETTLE_EPS || self.coeff >= 1.0 {
            self.current = self.target;
        } else {
            self.current += self.coeff * diff;
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct SvfStageState {
    ic1eq: f64,
    ic2eq: f64,
}

impl SvfStageState {
    fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    fn process_sample(&mut self, v0: f64, coeffs: &SvfCoefficients, drive: f64) -> (f64, f64) {
        let v3 = v0 - self.ic2eq;
        let v1_raw = coeffs.a1 * self.ic1eq + coeffs.a2 * v3;
        let v1 = if drive > 1.0e-6 {
            soft_clip_unity(v1_raw, drive)
        } else {
            v1_raw
        };
        let v2 = self.ic2eq + coeffs.a2 * self.ic1eq + coeffs.a3 * v3;

        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);

        let y = coeffs.weights.m0 * v0 + coeffs.weights.m1 * v1 + coeffs.weights.m2 * v2;
        (y, v1)
    }
}

#[derive(Debug, Clone, Copy)]
struct SvfChannelCore {
    stage1: SvfStageState,
    stage2: SvfStageState,
}

impl SvfChannelCore {
    fn new() -> Self {
        Self {
            stage1: SvfStageState::new(),
            stage2: SvfStageState::new(),
        }
    }

    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    fn process_sample(
        &mut self,
        input: f64,
        coeffs_s1: &SvfCoefficients,
        coeffs_s2: &SvfCoefficients,
        slope: FilterSlope,
        drive: f64,
    ) -> (f64, f64) {
        let (y1, bp1) = self.stage1.process_sample(input, coeffs_s1, drive);
        match slope {
            FilterSlope::Db12 => (y1, bp1),
            FilterSlope::Db24 => {
                let (y2, bp2) = self.stage2.process_sample(y1, coeffs_s2, drive);
                let peak_bp = max_f64(abs_f64(bp1), abs_f64(bp2));
                (y2, peak_bp)
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct StateVariableMorphFilter {
    config: SvfMorphConfig,
    log_cutoff_smoother: OnePoleSmoother,
    log_q_smoother: OnePoleSmoother,
    morph_smoother: OnePoleSmoother,
    notch_depth_smoother: OnePoleSmoother,
    mix_smoother: OnePoleSmoother,
    gain_smoother: OnePoleSmoother,
    drive_smoother: OnePoleSmoother,
    offset_smoother: OnePoleSmoother,
    left_core: SvfChannelCore,
    right_core: SvfChannelCore,
    cached_left_s1: SvfCoefficients,
    cached_left_s2: SvfCoefficients,
    cached_right_s1: SvfCoefficients,
    cached_right_s2: SvfCoefficients,
    coeffs_dirty: bool,
    input_peak: f64,
    output_peak: f64,
    bandpass_peak: f64,
    processed_frames: u64,
    non_finite_input_count: u64,
}

impl StateVariableMorphFilter {
    pub fn new(config: SvfMorphConfig) -> Result<Self, SvfMorphError> {
        config.validate()?;
        let sr = config.sample_rate;
        let sm = config.smoothing_time_ms;
        let log_cutoff = ln_f64(config.cutoff_hz);
        let log_q = ln_f64(config.resonance_q);
        let gain_lin = db_to_linear(config.output_gain_db);

        let (ls1, ls2, rs1, rs2) = compute_channel_pair_coeffs(
            sr,
            config.cutoff_hz,
            config.resonance_q,
            config.morph,
            config.notch_depth,
            config.morph_mode,
            config.blend_law,
            config.slope,
            config.stereo_offset_semitones,
        );

        Ok(Self {
            config,
            log_cutoff_smoother: OnePoleSmoother::new(log_cutoff, sr, sm),
            log_q_smoother: OnePoleSmoother::new(log_q, sr, sm),
            morph_smoother: OnePoleSmoother::new(config.morph, sr, sm),
            notch_depth_smoother: OnePoleSmoother::new(config.notch_depth, sr, sm),
            mix_smoother: OnePoleSmoother::new(config.mix, sr, sm),
            gain_smoother: OnePoleSmoother::new(gain_lin, sr, sm),
            drive_smoother: OnePoleSmoother::new(config.drive, sr, sm),
            offset_smoother: OnePoleSmoother::new(config.stereo_offset_semitones, sr, sm),
            left_core: SvfChannelCore::new(),
            right_core: SvfChannelCore::new(),
            cached_left_s1: ls1,
            cached_left_s2: ls2,
            cached_right_s1: rs1,
            cached_right_s2: rs2,
            coeffs_dirty: false,
            input_peak: 0.0,
            output_peak: 0.0,
            bandpass_peak: 0.0,
            processed_frames: 0,
            non_finite_input_count: 0,
        })
    }

    pub fn from_preset(sample_rate: f64, preset: SvfMorphPreset) -> Result<Self, SvfMorphError> {
        let cfg = SvfMorphConfig::from_preset(sample_rate, preset);
        Self::new(cfg)
    }

    pub fn config(&self) -> SvfMorphConfig {
        self.config
    }

    pub fn update_config(&mut self, config: SvfMorphConfig) -> Result<(), SvfMorphError> {
        config.validate()?;
        let sr_changed = abs_f64(config.sample_rate - self.config.sample_rate) > 1.0e-9;
        let sm_changed = abs_f64(config.smoothing_time_ms - self.config.smoothing_time_ms) > 1.0e-9;
        let discrete_changed = config.morph_mode != self.config.morph_mode
            || config.blend_law != self.config.blend_law
            || config.slope != self.config.slope;

        self.config = config;

        if sr_changed || sm_changed {
            let sr = config.sample_rate;
            let sm = config.smoothing_time_ms;
            self.log_cutoff_smoother.set_time_ms(sr, sm);
            self.log_q_smoother.set_time_ms(sr, sm);
            self.morph_smoother.set_time_ms(sr, sm);
            self.notch_depth_smoother.set_time_ms(sr, sm);
            self.mix_smoother.set_time_ms(sr, sm);
            self.gain_smoother.set_time_ms(sr, sm);
            self.drive_smoother.set_time_ms(sr, sm);
            self.offset_smoother.set_time_ms(sr, sm);
        }

        self.log_cutoff_smoother
            .set_target(ln_f64(config.cutoff_hz));
        self.log_q_smoother.set_target(ln_f64(config.resonance_q));
        self.morph_smoother.set_target(config.morph);
        self.notch_depth_smoother.set_target(config.notch_depth);
        self.mix_smoother.set_target(config.mix);
        self.gain_smoother
            .set_target(db_to_linear(config.output_gain_db));
        self.drive_smoother.set_target(config.drive);
        self.offset_smoother
            .set_target(config.stereo_offset_semitones);

        if sr_changed || discrete_changed || !self.all_smoothers_settled() {
            self.coeffs_dirty = true;
        }
        Ok(())
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), SvfMorphError> {
        let mut next = self.config;
        next.cutoff_hz = cutoff_hz;
        self.update_config(next)
    }

    pub fn set_resonance_q(&mut self, resonance_q: f64) -> Result<(), SvfMorphError> {
        let mut next = self.config;
        next.resonance_q = resonance_q;
        self.update_config(next)
    }

    pub fn set_morph(&mut self, morph: f64) -> Result<(), SvfMorphError> {
        let mut next = self.config;
        next.morph = morph;
        self.update_config(next)
    }

    pub fn set_notch_depth(&mut self, notch_depth: f64) -> Result<(), SvfMorphError> {
        let mut next = self.config;
        next.notch_depth = notch_depth;
        self.update_config(next)
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), SvfMorphError> {
        let mut next = self.config;
        next.mix = mix;
        self.update_config(next)
    }

    pub fn set_output_gain_db(&mut self, gain_db: f64) -> Result<(), SvfMorphError> {
        let mut next = self.config;
        next.output_gain_db = gain_db;
        self.update_config(next)
    }

    pub fn set_drive(&mut self, drive: f64) -> Result<(), SvfMorphError> {
        let mut next = self.config;
        next.drive = drive;
        self.update_config(next)
    }

    pub fn set_stereo_offset_semitones(&mut self, semitones: f64) -> Result<(), SvfMorphError> {
        let mut next = self.config;
        next.stereo_offset_semitones = semitones;
        self.update_config(next)
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn snap_parameters(&mut self) {
        self.log_cutoff_smoother.snap();
        self.log_q_smoother.snap();
        self.morph_smoother.snap();
        self.notch_depth_smoother.snap();
        self.mix_smoother.snap();
        self.gain_smoother.snap();
        self.drive_smoother.snap();
        self.offset_smoother.snap();
        self.refresh_coefficients(
            exp_f64(self.log_cutoff_smoother.current),
            exp_f64(self.log_q_smoother.current),
            self.morph_smoother.current,
            self.notch_depth_smoother.current,
            self.offset_smoother.current,
        );
        self.coeffs_dirty = false;
    }

    pub fn reset_state(&mut self) {
        self.left_core.reset();
        self.right_core.reset();
        self.input_peak = 0.0;
        self.output_peak = 0.0;
        self.bandpass_peak = 0.0;
    }

    pub fn reset_telemetry(&mut self) {
        self.input_peak = 0.0;
        self.output_peak = 0.0;
        self.bandpass_peak = 0.0;
        self.processed_frames = 0;
        self.non_finite_input_count = 0;
    }

    pub fn telemetry(&self) -> SvfMorphTelemetry {
        SvfMorphTelemetry {
            input_peak_linear: self.input_peak,
            output_peak_linear: self.output_peak,
            bandpass_peak_linear: self.bandpass_peak,
            active_cutoff_hz: exp_f64(self.log_cutoff_smoother.current),
            active_resonance_q: exp_f64(self.log_q_smoother.current),
            active_morph: self.morph_smoother.current,
            active_notch_depth: self.notch_depth_smoother.current,
            smoothing_active: !self.all_smoothers_settled(),
            processed_frames: self.processed_frames,
            non_finite_input_count: self.non_finite_input_count,
        }
    }

    pub fn active_left_coefficients(&self) -> SvfCoefficients {
        self.cached_left_s1
    }

    pub fn active_right_coefficients(&self) -> SvfCoefficients {
        self.cached_right_s1
    }

    pub fn process_mono_sample(&mut self, input: f64) -> f64 {
        let clean = self.sanitize_input(input);
        self.input_peak = max_f64(self.input_peak, abs_f64(clean));
        let (mix, gain, drive) = self.step_smoothers();

        if self.config.bypass {
            self.output_peak = max_f64(self.output_peak, abs_f64(clean));
            self.processed_frames = self.processed_frames.saturating_add(1);
            return clean;
        }

        let (wet, bp) = self.left_core.process_sample(
            clean,
            &self.cached_left_s1,
            &self.cached_left_s2,
            self.config.slope,
            drive,
        );
        self.bandpass_peak = max_f64(self.bandpass_peak, abs_f64(bp));
        let out = (clean * (1.0 - mix) + wet * mix) * gain;
        self.output_peak = max_f64(self.output_peak, abs_f64(out));
        self.processed_frames = self.processed_frames.saturating_add(1);
        out
    }

    pub fn process_stereo_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let clean_l = self.sanitize_input(left);
        let clean_r = self.sanitize_input(right);
        self.input_peak = max_f64(self.input_peak, max_f64(abs_f64(clean_l), abs_f64(clean_r)));
        let (mix, gain, drive) = self.step_smoothers();

        if self.config.bypass {
            self.output_peak = max_f64(
                self.output_peak,
                max_f64(abs_f64(clean_l), abs_f64(clean_r)),
            );
            self.processed_frames = self.processed_frames.saturating_add(1);
            return (clean_l, clean_r);
        }

        let (wet_l, wet_r, bp_peak) = match self.config.stereo_topology {
            StereoTopology::StereoLinked => {
                let (yl, bpl) = self.left_core.process_sample(
                    clean_l,
                    &self.cached_left_s1,
                    &self.cached_left_s2,
                    self.config.slope,
                    drive,
                );
                let (yr, bpr) = self.right_core.process_sample(
                    clean_r,
                    &self.cached_right_s1,
                    &self.cached_right_s2,
                    self.config.slope,
                    drive,
                );
                (yl, yr, max_f64(abs_f64(bpl), abs_f64(bpr)))
            }
            StereoTopology::MidOnly => {
                let mid = 0.5 * (clean_l + clean_r);
                let side = 0.5 * (clean_l - clean_r);
                let (ym, bpm) = self.left_core.process_sample(
                    mid,
                    &self.cached_left_s1,
                    &self.cached_left_s2,
                    self.config.slope,
                    drive,
                );
                (ym + side, ym - side, abs_f64(bpm))
            }
            StereoTopology::SideOnly => {
                let mid = 0.5 * (clean_l + clean_r);
                let side = 0.5 * (clean_l - clean_r);
                let (ys, bps) = self.right_core.process_sample(
                    side,
                    &self.cached_right_s1,
                    &self.cached_right_s2,
                    self.config.slope,
                    drive,
                );
                (mid + ys, mid - ys, abs_f64(bps))
            }
            StereoTopology::MidSideLinked => {
                let mid = 0.5 * (clean_l + clean_r);
                let side = 0.5 * (clean_l - clean_r);
                let (ym, bpm) = self.left_core.process_sample(
                    mid,
                    &self.cached_left_s1,
                    &self.cached_left_s2,
                    self.config.slope,
                    drive,
                );
                let (ys, bps) = self.right_core.process_sample(
                    side,
                    &self.cached_right_s1,
                    &self.cached_right_s2,
                    self.config.slope,
                    drive,
                );
                (ym + ys, ym - ys, max_f64(abs_f64(bpm), abs_f64(bps)))
            }
        };

        self.bandpass_peak = max_f64(self.bandpass_peak, bp_peak);
        let out_l = (clean_l * (1.0 - mix) + wet_l * mix) * gain;
        let out_r = (clean_r * (1.0 - mix) + wet_r * mix) * gain;
        self.output_peak = max_f64(self.output_peak, max_f64(abs_f64(out_l), abs_f64(out_r)));
        self.processed_frames = self.processed_frames.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_mono_block_in_place(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_mono_sample(*sample);
        }
    }

    pub fn process_mono_block_strict(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), SvfMorphError> {
        if input.len() != output.len() {
            return Err(SvfMorphError::BufferLengthMismatch);
        }
        for &s in input {
            if !s.is_finite() {
                return Err(SvfMorphError::NonFiniteInput);
            }
        }
        for (inp, out) in input.iter().zip(output.iter_mut()) {
            *out = self.process_mono_sample(*inp);
        }
        Ok(())
    }

    pub fn process_stereo_block_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), SvfMorphError> {
        if left.len() != right.len() {
            return Err(SvfMorphError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_stereo_frame(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }

    pub fn process_interleaved_in_place(
        &mut self,
        interleaved: &mut [f64],
        channels: usize,
    ) -> Result<(), SvfMorphError> {
        match channels {
            1 => {
                self.process_mono_block_in_place(interleaved);
                Ok(())
            }
            2 => {
                if !interleaved.len().is_multiple_of(2) {
                    return Err(SvfMorphError::BufferLengthMismatch);
                }
                for frame in interleaved.chunks_exact_mut(2) {
                    let (ol, or) = self.process_stereo_frame(frame[0], frame[1]);
                    frame[0] = ol;
                    frame[1] = or;
                }
                Ok(())
            }
            _ => Err(SvfMorphError::InvalidChannelCount),
        }
    }

    pub fn frequency_response(&self, frequency_hz: f64) -> FrequencyResponsePoint {
        evaluate_frequency_response(&self.config, frequency_hz)
    }

    pub fn compute_frequency_response_grid(
        &self,
        freqs_hz: &[f64],
        out: &mut [FrequencyResponsePoint],
    ) -> Result<(), SvfMorphError> {
        if freqs_hz.len() != out.len() {
            return Err(SvfMorphError::BufferLengthMismatch);
        }
        for (f, dst) in freqs_hz.iter().zip(out.iter_mut()) {
            *dst = evaluate_frequency_response(&self.config, *f);
        }
        Ok(())
    }

    fn sanitize_input(&mut self, value: f64) -> f64 {
        if value.is_finite() {
            value
        } else {
            self.non_finite_input_count = self.non_finite_input_count.saturating_add(1);
            0.0
        }
    }

    fn all_smoothers_settled(&self) -> bool {
        self.log_cutoff_smoother.is_settled()
            && self.log_q_smoother.is_settled()
            && self.morph_smoother.is_settled()
            && self.notch_depth_smoother.is_settled()
            && self.mix_smoother.is_settled()
            && self.gain_smoother.is_settled()
            && self.drive_smoother.is_settled()
            && self.offset_smoother.is_settled()
    }

    fn step_smoothers(&mut self) -> (f64, f64, f64) {
        let coeff_moving = !self.log_cutoff_smoother.is_settled()
            || !self.log_q_smoother.is_settled()
            || !self.morph_smoother.is_settled()
            || !self.notch_depth_smoother.is_settled()
            || !self.offset_smoother.is_settled();

        let log_fc = self.log_cutoff_smoother.next();
        let log_q = self.log_q_smoother.next();
        let morph = self.morph_smoother.next();
        let notch_depth = self.notch_depth_smoother.next();
        let offset = self.offset_smoother.next();
        let mix = self.mix_smoother.next();
        let gain = self.gain_smoother.next();
        let drive = self.drive_smoother.next();

        if coeff_moving || self.coeffs_dirty {
            self.refresh_coefficients(exp_f64(log_fc), exp_f64(log_q), morph, notch_depth, offset);
            self.coeffs_dirty = false;
        }

        (mix, gain, drive)
    }

    fn refresh_coefficients(
        &mut self,
        cutoff_hz: f64,
        resonance_q: f64,
        morph: f64,
        notch_depth: f64,
        stereo_offset_semitones: f64,
    ) {
        let (ls1, ls2, rs1, rs2) = compute_channel_pair_coeffs(
            self.config.sample_rate,
            cutoff_hz,
            resonance_q,
            morph,
            notch_depth,
            self.config.morph_mode,
            self.config.blend_law,
            self.config.slope,
            stereo_offset_semitones,
        );
        self.cached_left_s1 = ls1;
        self.cached_left_s2 = ls2;
        self.cached_right_s1 = rs1;
        self.cached_right_s2 = rs2;
    }
}

pub fn compute_morph_weights(
    k: f64,
    morph: f64,
    notch_depth: f64,
    mode: MorphCurveMode,
    law: MorphBlendLaw,
) -> MorphWeights {
    let m = clamp_f64(morph, 0.0, 1.0);
    let d = clamp_f64(notch_depth, 0.0, 1.0);
    let lp = MorphWeights::lowpass();
    let bp = MorphWeights::bandpass_unity(k);
    let hp = MorphWeights::highpass(k);
    let nt = MorphWeights::notch(k, d);

    match mode {
        MorphCurveMode::NotchToBandpass => {
            let (wa, wb) = blend_pair(m, law);
            MorphWeights::blend(nt, bp, wa, wb)
        }
        MorphCurveMode::LowpassNotchHighpass => {
            if m <= 0.5 {
                let (wa, wb) = blend_pair(m * 2.0, law);
                MorphWeights::blend(lp, nt, wa, wb)
            } else {
                let (wa, wb) = blend_pair((m - 0.5) * 2.0, law);
                MorphWeights::blend(nt, hp, wa, wb)
            }
        }
        MorphCurveMode::LowpassBandpassHighpass => {
            if m <= 0.5 {
                let (wa, wb) = blend_pair(m * 2.0, law);
                MorphWeights::blend(lp, bp, wa, wb)
            } else {
                let (wa, wb) = blend_pair((m - 0.5) * 2.0, law);
                MorphWeights::blend(bp, hp, wa, wb)
            }
        }
        MorphCurveMode::FullCycleLpNotchHpBp => {
            let scaled = m * 4.0;
            if scaled < 1.0 {
                let (wa, wb) = blend_pair(scaled, law);
                MorphWeights::blend(lp, nt, wa, wb)
            } else if scaled < 2.0 {
                let (wa, wb) = blend_pair(scaled - 1.0, law);
                MorphWeights::blend(nt, hp, wa, wb)
            } else if scaled < 3.0 {
                let (wa, wb) = blend_pair(scaled - 2.0, law);
                MorphWeights::blend(hp, bp, wa, wb)
            } else {
                let (wa, wb) = blend_pair(scaled - 3.0, law);
                MorphWeights::blend(bp, lp, wa, wb)
            }
        }
    }
}

pub fn compute_svf_coefficients(
    sample_rate: f64,
    cutoff_hz: f64,
    resonance_q: f64,
    morph: f64,
    notch_depth: f64,
    mode: MorphCurveMode,
    law: MorphBlendLaw,
) -> SvfCoefficients {
    let max_fc = sample_rate * NYQUIST_SAFETY_RATIO;
    let fc = clamp_f64(cutoff_hz, MIN_CUTOFF_HZ, max_fc);
    let q = clamp_f64(resonance_q, MIN_Q, MAX_Q);
    let arg = clamp_f64(PI * fc / sample_rate, 1.0e-6, MAX_TAN_ARG);
    let g = tan_f64(arg);
    let k = 1.0 / q;
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    let a3 = g * a2;
    let weights = compute_morph_weights(k, morph, notch_depth, mode, law);
    SvfCoefficients {
        g,
        k,
        a1,
        a2,
        a3,
        weights,
    }
}

pub fn evaluate_frequency_response(
    config: &SvfMorphConfig,
    frequency_hz: f64,
) -> FrequencyResponsePoint {
    let f = clamp_f64(frequency_hz, 0.0, config.sample_rate * 0.4999);
    let (s1, s2) = compute_stage_pair_coeffs(
        config.sample_rate,
        config.cutoff_hz,
        config.resonance_q,
        config.morph,
        config.notch_depth,
        config.morph_mode,
        config.blend_law,
        config.slope,
    );

    let omega = clamp_f64(PI * f / config.sample_rate, 0.0, MAX_TAN_ARG);
    let w = tan_f64(omega);

    let h1 = eval_stage_transfer(&s1, w);
    let h_wet = match config.slope {
        FilterSlope::Db12 => h1,
        FilterSlope::Db24 => {
            let h2 = eval_stage_transfer(&s2, w);
            complex_mul(h1, h2)
        }
    };

    let (re, im) = if config.bypass {
        (1.0, 0.0)
    } else {
        let gain = db_to_linear(config.output_gain_db);
        let dry_w = 1.0 - config.mix;
        let wet_w = config.mix;
        ((dry_w + wet_w * h_wet.0) * gain, (wet_w * h_wet.1) * gain)
    };

    let mag = sqrt_f64(re * re + im * im);
    let mag_db = linear_to_db(mag);
    let phase = atan2_f64(im, re);

    FrequencyResponsePoint {
        frequency_hz: f,
        magnitude_linear: mag,
        magnitude_db: mag_db,
        phase_rad: phase,
    }
}

fn eval_stage_transfer(c: &SvfCoefficients, w: f64) -> (f64, f64) {
    let g = c.g;
    let k = c.k;
    let den_re = g * g - w * w;
    let den_im = g * k * w;
    let den_norm = den_re * den_re + den_im * den_im;
    if den_norm <= 1.0e-30 {
        return (c.weights.m0, 0.0);
    }

    let bp_re = (g * w * den_im) / den_norm;
    let bp_im = (g * w * den_re) / den_norm;

    let lp_re = (g * g * den_re) / den_norm;
    let lp_im = (-g * g * den_im) / den_norm;

    let re = c.weights.m0 + c.weights.m1 * bp_re + c.weights.m2 * lp_re;
    let im = c.weights.m1 * bp_im + c.weights.m2 * lp_im;
    (re, im)
}

fn complex_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

#[allow(clippy::too_many_arguments)]
fn compute_stage_pair_coeffs(
    sample_rate: f64,
    cutoff_hz: f64,
    resonance_q: f64,
    morph: f64,
    notch_depth: f64,
    mode: MorphCurveMode,
    law: MorphBlendLaw,
    slope: FilterSlope,
) -> (SvfCoefficients, SvfCoefficients) {
    match slope {
        FilterSlope::Db12 => {
            let c = compute_svf_coefficients(
                sample_rate,
                cutoff_hz,
                resonance_q,
                morph,
                notch_depth,
                mode,
                law,
            );
            (c, c)
        }
        FilterSlope::Db24 => {
            let q_stage = clamp_f64(sqrt_f64(resonance_q), MIN_Q, MAX_Q);
            let c1 = compute_svf_coefficients(
                sample_rate,
                cutoff_hz,
                q_stage,
                morph,
                notch_depth,
                mode,
                law,
            );
            let c2 = compute_svf_coefficients(
                sample_rate,
                cutoff_hz,
                q_stage,
                morph,
                notch_depth,
                mode,
                law,
            );
            (c1, c2)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_channel_pair_coeffs(
    sample_rate: f64,
    cutoff_hz: f64,
    resonance_q: f64,
    morph: f64,
    notch_depth: f64,
    mode: MorphCurveMode,
    law: MorphBlendLaw,
    slope: FilterSlope,
    stereo_offset_semitones: f64,
) -> (
    SvfCoefficients,
    SvfCoefficients,
    SvfCoefficients,
    SvfCoefficients,
) {
    let (ls1, ls2) = compute_stage_pair_coeffs(
        sample_rate,
        cutoff_hz,
        resonance_q,
        morph,
        notch_depth,
        mode,
        law,
        slope,
    );
    if abs_f64(stereo_offset_semitones) <= 1.0e-9 {
        return (ls1, ls2, ls1, ls2);
    }
    let ratio = exp_f64(stereo_offset_semitones * (LN_2 / 12.0));
    let right_fc = clamp_f64(
        cutoff_hz * ratio,
        MIN_CUTOFF_HZ,
        sample_rate * NYQUIST_SAFETY_RATIO,
    );
    let (rs1, rs2) = compute_stage_pair_coeffs(
        sample_rate,
        right_fc,
        resonance_q,
        morph,
        notch_depth,
        mode,
        law,
        slope,
    );
    (ls1, ls2, rs1, rs2)
}

fn blend_pair(t: f64, law: MorphBlendLaw) -> (f64, f64) {
    let u = clamp_f64(t, 0.0, 1.0);
    match law {
        MorphBlendLaw::Linear => (1.0 - u, u),
        MorphBlendLaw::EqualPower => {
            let (s, c) = sin_cos_f64(u * FRAC_PI_2);
            (c, s)
        }
        MorphBlendLaw::CosineSmooth => {
            let (_, c) = sin_cos_f64(u * PI);
            let wb = 0.5 * (1.0 - c);
            (1.0 - wb, wb)
        }
    }
}

fn compute_smoothing_coeff(sample_rate: f64, time_ms: f64) -> f64 {
    if time_ms <= 1.0e-6 {
        return 1.0;
    }
    let tau_samples = (time_ms * 0.001) * sample_rate;
    if tau_samples <= 1.0e-6 {
        1.0
    } else {
        clamp_f64(1.0 - exp_f64(-1.0 / tau_samples), 0.0, 1.0)
    }
}

fn soft_clip_unity(x: f64, drive: f64) -> f64 {
    tanh_f64(x * drive) / drive
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

pub fn linear_to_db(linear: f64) -> f64 {
    let clamped = max_f64(abs_f64(linear), MIN_LINEAR_FLOOR);
    20.0 * ln_f64(clamped) / LN_10
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    min_f64(max_f64(x, lo), hi)
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1);
    let mut y = f64::from_bits(approx_bits);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > 709.0 {
        return f64::MAX;
    }
    if x < -708.0 {
        return 0.0;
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
    let mut n = 1;
    while n <= 14 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }

    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let mut exponent = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mantissa_bits = (bits & 0x000f_ffff_ffff_ffff_u64) | 0x3ff0_0000_0000_0000_u64;
    let mut m = f64::from_bits(mantissa_bits);
    if m > SQRT_2 {
        m *= 0.5;
        exponent += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = 0.0;
    let mut denom = 1.0;
    let mut i = 0;
    while i < 10 {
        sum += power / denom;
        power *= t2;
        denom += 2.0;
        i += 1;
    }
    2.0 * sum + (exponent as f64) * LN_2
}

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

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let turns = x / TAU;
    let k_turns = if turns >= 0.0 {
        (turns + 0.5) as i64
    } else {
        (turns - 0.5) as i64
    };
    let mut r = x - (k_turns as f64) * TAU;

    let mut flip_sin = false;
    let mut flip_cos = false;
    if r > PI {
        r -= TAU;
    } else if r < -PI {
        r += TAU;
    }
    if r > FRAC_PI_2 {
        r = PI - r;
        flip_cos = true;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
        flip_cos = true;
    }

    let swap = abs_f64(r) > FRAC_PI_4;
    let u = if swap {
        if r >= 0.0 {
            FRAC_PI_2 - r
        } else {
            flip_sin = !flip_sin;
            FRAC_PI_2 + r
        }
    } else {
        r
    };

    let u2 = u * u;
    let s_poly = u
        * (1.0
            - u2 / 6.0
                * (1.0
                    - u2 / 20.0
                        * (1.0
                            - u2 / 42.0
                                * (1.0 - u2 / 72.0 * (1.0 - u2 / 110.0 * (1.0 - u2 / 156.0))))));
    let c_poly = 1.0
        - u2 / 2.0
            * (1.0
                - u2 / 12.0
                    * (1.0
                        - u2 / 30.0 * (1.0 - u2 / 56.0 * (1.0 - u2 / 90.0 * (1.0 - u2 / 132.0)))));

    let (mut s, mut c) = if swap {
        (c_poly, s_poly)
    } else {
        (s_poly, c_poly)
    };
    if flip_sin {
        s = -s;
    }
    if flip_cos {
        c = -c;
    }
    (s, c)
}

fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    if abs_f64(c) < 1.0e-12 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

fn atan_unit(z: f64) -> f64 {
    let u = z / (1.0 + sqrt_f64(1.0 + z * z));
    let v = u / (1.0 + sqrt_f64(1.0 + u * u));
    let v2 = v * v;
    let mut term = v;
    let mut sum = 0.0;
    let mut sign = 1.0;
    let mut denom = 1.0;
    let mut i = 0;
    while i < 10 {
        sum += sign * term / denom;
        term *= v2;
        sign = -sign;
        denom += 2.0;
        i += 1;
    }
    4.0 * sum
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_unit(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            atan_unit(y / x) + PI
        } else {
            atan_unit(y / x) - PI
        }
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
