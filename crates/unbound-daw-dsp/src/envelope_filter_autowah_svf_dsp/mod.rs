#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const DENORMAL_THRESHOLD: f64 = 1.0e-15;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_CUTOFF_HZ: f64 = 15.0;
const NYQUIST_SAFETY_RATIO: f64 = 0.45;
const MIN_RESONANCE_Q: f64 = 0.3;
const MAX_RESONANCE_Q: f64 = 24.0;
const MIN_ENV_TIME_MS: f64 = 0.1;
const MAX_ENV_TIME_MS: f64 = 5000.0;
const MIN_THRESHOLD_DB: f64 = -96.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_SENSITIVITY: f64 = 0.0;
const MAX_SENSITIVITY: f64 = 4.0;
const MIN_GAIN_DB: f64 = -48.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_SMOOTHING_MS: f64 = 0.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const MIN_DRIVE: f64 = 0.0;
const MAX_DRIVE: f64 = 4.0;

pub fn min_sample_rate_hz() -> f64 {
    MIN_SAMPLE_RATE_HZ
}

pub fn max_sample_rate_hz() -> f64 {
    MAX_SAMPLE_RATE_HZ
}

pub fn min_cutoff_hz() -> f64 {
    MIN_CUTOFF_HZ
}

pub fn min_resonance_q() -> f64 {
    MIN_RESONANCE_Q
}

pub fn max_resonance_q() -> f64 {
    MAX_RESONANCE_Q
}

pub fn min_envelope_time_ms() -> f64 {
    MIN_ENV_TIME_MS
}

pub fn max_envelope_time_ms() -> f64 {
    MAX_ENV_TIME_MS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoWahError {
    InvalidSampleRate,
    InvalidFrequencyRange,
    InvalidResonance,
    InvalidEnvelopeTime,
    InvalidThreshold,
    InvalidSensitivity,
    InvalidSidechainBand,
    InvalidGainDb,
    InvalidMix,
    InvalidSmoothingMs,
    InvalidDrive,
    NonFiniteInput,
    BufferLengthMismatch,
}

impl AutoWahError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidFrequencyRange => {
                "截止频率范围无效：基础与峰值截止频率必须为有限正数、低于奈奎斯特安全上限且基础频率不大于峰值频率"
            }
            Self::InvalidResonance => "谐振 Q 值无效：必须为有限数且位于 0.3 至 24.0 之间",
            Self::InvalidEnvelopeTime => {
                "包络时间常数无效：起音与释放时间必须为有限正数且位于 0.1 毫秒至 5000.0 毫秒之间"
            }
            Self::InvalidThreshold => "触发阈值无效：必须为有限数且位于 -96.0 分贝至 0.0 分贝之间",
            Self::InvalidSensitivity => "包络灵敏度无效：必须为有限数且位于 0.0 至 4.0 之间",
            Self::InvalidSidechainBand => {
                "侧链带通频率无效：低切与高切频率必须为有限正数、低于奈奎斯特安全上限且低切小于高切"
            }
            Self::InvalidGainDb => {
                "增益参数无效：输入与输出增益必须为有限数且位于 -48.0 分贝至 24.0 分贝之间"
            }
            Self::InvalidMix => "干湿比无效：必须为有限数且位于 0.0 至 1.0 之间",
            Self::InvalidSmoothingMs => {
                "参数平滑时间无效：必须为有限数且位于 0.0 毫秒至 500.0 毫秒之间"
            }
            Self::InvalidDrive => "谐振软饱和驱动量无效：必须为有限数且位于 0.0 至 4.0 之间",
            Self::NonFiniteInput => "输入音频采样包含非有限数值（NaN 或 Inf）",
            Self::BufferLengthMismatch => "立体声左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for AutoWahError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for AutoWahError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    LowPass,
    BandPass,
    HighPass,
    Notch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoMode {
    Linked,
    DualIndependent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoWahPreset {
    FunkBass,
    ClassicWah,
    SynthSweep,
    SubFilter,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoWahConfig {
    pub sample_rate_hz: f64,
    pub filter_mode: FilterMode,
    pub detection_mode: DetectionMode,
    pub sweep_direction: SweepDirection,
    pub invert_polarity: bool,
    pub stereo_mode: StereoMode,
    pub min_freq_hz: f64,
    pub max_freq_hz: f64,
    pub resonance_q: f64,
    pub resonance_drive: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub threshold_db: f64,
    pub sensitivity: f64,
    pub sidechain_filter_enabled: bool,
    pub sidechain_low_hz: f64,
    pub sidechain_high_hz: f64,
    pub input_gain_db: f64,
    pub output_gain_db: f64,
    pub dry_wet_mix: f64,
    pub smoothing_ms: f64,
}

impl AutoWahConfig {
    pub fn from_preset(preset: AutoWahPreset, sample_rate_hz: f64) -> Result<Self, AutoWahError> {
        let cfg = match preset {
            AutoWahPreset::FunkBass => Self {
                sample_rate_hz,
                filter_mode: FilterMode::LowPass,
                detection_mode: DetectionMode::Peak,
                sweep_direction: SweepDirection::Up,
                invert_polarity: false,
                stereo_mode: StereoMode::Linked,
                min_freq_hz: 110.0,
                max_freq_hz: 2400.0,
                resonance_q: 4.2,
                resonance_drive: 0.45,
                attack_ms: 4.0,
                release_ms: 110.0,
                threshold_db: -36.0,
                sensitivity: 1.6,
                sidechain_filter_enabled: true,
                sidechain_low_hz: 60.0,
                sidechain_high_hz: 1800.0,
                input_gain_db: 0.0,
                output_gain_db: 0.0,
                dry_wet_mix: 0.85,
                smoothing_ms: 5.0,
            },
            AutoWahPreset::ClassicWah => Self {
                sample_rate_hz,
                filter_mode: FilterMode::BandPass,
                detection_mode: DetectionMode::Peak,
                sweep_direction: SweepDirection::Up,
                invert_polarity: false,
                stereo_mode: StereoMode::Linked,
                min_freq_hz: 320.0,
                max_freq_hz: 2200.0,
                resonance_q: 5.0,
                resonance_drive: 0.3,
                attack_ms: 8.0,
                release_ms: 160.0,
                threshold_db: -32.0,
                sensitivity: 1.4,
                sidechain_filter_enabled: true,
                sidechain_low_hz: 120.0,
                sidechain_high_hz: 3200.0,
                input_gain_db: 0.0,
                output_gain_db: 1.5,
                dry_wet_mix: 1.0,
                smoothing_ms: 6.0,
            },
            AutoWahPreset::SynthSweep => Self {
                sample_rate_hz,
                filter_mode: FilterMode::LowPass,
                detection_mode: DetectionMode::Rms,
                sweep_direction: SweepDirection::Up,
                invert_polarity: false,
                stereo_mode: StereoMode::DualIndependent,
                min_freq_hz: 140.0,
                max_freq_hz: 6200.0,
                resonance_q: 6.5,
                resonance_drive: 0.65,
                attack_ms: 15.0,
                release_ms: 280.0,
                threshold_db: -40.0,
                sensitivity: 1.8,
                sidechain_filter_enabled: true,
                sidechain_low_hz: 80.0,
                sidechain_high_hz: 4500.0,
                input_gain_db: 0.0,
                output_gain_db: -1.0,
                dry_wet_mix: 0.9,
                smoothing_ms: 8.0,
            },
            AutoWahPreset::SubFilter => Self {
                sample_rate_hz,
                filter_mode: FilterMode::LowPass,
                detection_mode: DetectionMode::Rms,
                sweep_direction: SweepDirection::Down,
                invert_polarity: false,
                stereo_mode: StereoMode::Linked,
                min_freq_hz: 55.0,
                max_freq_hz: 720.0,
                resonance_q: 2.2,
                resonance_drive: 0.2,
                attack_ms: 12.0,
                release_ms: 220.0,
                threshold_db: -34.0,
                sensitivity: 1.3,
                sidechain_filter_enabled: true,
                sidechain_low_hz: 35.0,
                sidechain_high_hz: 600.0,
                input_gain_db: 0.0,
                output_gain_db: 0.5,
                dry_wet_mix: 0.75,
                smoothing_ms: 10.0,
            },
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), AutoWahError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(AutoWahError::InvalidSampleRate);
        }
        let max_safe_hz = self.sample_rate_hz * NYQUIST_SAFETY_RATIO;
        if !self.min_freq_hz.is_finite()
            || !self.max_freq_hz.is_finite()
            || self.min_freq_hz < MIN_CUTOFF_HZ
            || self.max_freq_hz > max_safe_hz
            || self.min_freq_hz > self.max_freq_hz
        {
            return Err(AutoWahError::InvalidFrequencyRange);
        }
        if !self.resonance_q.is_finite()
            || self.resonance_q < MIN_RESONANCE_Q
            || self.resonance_q > MAX_RESONANCE_Q
        {
            return Err(AutoWahError::InvalidResonance);
        }
        if !self.resonance_drive.is_finite()
            || self.resonance_drive < MIN_DRIVE
            || self.resonance_drive > MAX_DRIVE
        {
            return Err(AutoWahError::InvalidDrive);
        }
        if !self.attack_ms.is_finite()
            || !self.release_ms.is_finite()
            || self.attack_ms < MIN_ENV_TIME_MS
            || self.attack_ms > MAX_ENV_TIME_MS
            || self.release_ms < MIN_ENV_TIME_MS
            || self.release_ms > MAX_ENV_TIME_MS
        {
            return Err(AutoWahError::InvalidEnvelopeTime);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(AutoWahError::InvalidThreshold);
        }
        if !self.sensitivity.is_finite()
            || self.sensitivity < MIN_SENSITIVITY
            || self.sensitivity > MAX_SENSITIVITY
        {
            return Err(AutoWahError::InvalidSensitivity);
        }
        if !self.sidechain_low_hz.is_finite()
            || !self.sidechain_high_hz.is_finite()
            || self.sidechain_low_hz < MIN_CUTOFF_HZ
            || self.sidechain_high_hz > max_safe_hz
            || self.sidechain_low_hz >= self.sidechain_high_hz
        {
            return Err(AutoWahError::InvalidSidechainBand);
        }
        if !self.input_gain_db.is_finite()
            || !self.output_gain_db.is_finite()
            || self.input_gain_db < MIN_GAIN_DB
            || self.input_gain_db > MAX_GAIN_DB
            || self.output_gain_db < MIN_GAIN_DB
            || self.output_gain_db > MAX_GAIN_DB
        {
            return Err(AutoWahError::InvalidGainDb);
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(AutoWahError::InvalidMix);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(AutoWahError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoWahTelemetry {
    pub envelope_left: f64,
    pub envelope_right: f64,
    pub envelope_linked: f64,
    pub cutoff_hz_left: f64,
    pub cutoff_hz_right: f64,
    pub clip_count: u64,
    pub sanitized_non_finite_count: u64,
    pub samples_processed: u64,
}

#[derive(Debug, Clone, Copy)]
struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    fn new(initial: f64, smoothing_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: time_ms_to_coeff(smoothing_ms, sample_rate_hz),
        }
    }

    fn set_target(&mut self, target: f64, smoothing_ms: f64, sample_rate_hz: f64) {
        self.target = target;
        self.coeff = time_ms_to_coeff(smoothing_ms, sample_rate_hz);
    }

    fn reset_immediate(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f64 {
        if self.coeff >= 1.0 {
            self.current = self.target;
        } else {
            self.current += self.coeff * (self.target - self.current);
            if abs_f64(self.target - self.current) < DENORMAL_THRESHOLD {
                self.current = self.target;
            }
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct SidechainBandpass {
    hp_state: f64,
    hp_prev_in: f64,
    lp_state: f64,
    hp_alpha: f64,
    lp_alpha: f64,
}

impl SidechainBandpass {
    fn new(low_hz: f64, high_hz: f64, sample_rate_hz: f64) -> Self {
        let mut filter = Self {
            hp_state: 0.0,
            hp_prev_in: 0.0,
            lp_state: 0.0,
            hp_alpha: 0.0,
            lp_alpha: 1.0,
        };
        filter.update_coeffs(low_hz, high_hz, sample_rate_hz);
        filter
    }

    fn update_coeffs(&mut self, low_hz: f64, high_hz: f64, sample_rate_hz: f64) {
        let max_safe = sample_rate_hz * NYQUIST_SAFETY_RATIO;
        let lo = clamp_f64(low_hz, MIN_CUTOFF_HZ, max_safe);
        let hi = clamp_f64(high_hz, lo, max_safe);
        let dt = 1.0 / sample_rate_hz;
        let rc_hp = 1.0 / (2.0 * PI * lo);
        self.hp_alpha = rc_hp / (rc_hp + dt);
        let rc_lp = 1.0 / (2.0 * PI * hi);
        self.lp_alpha = dt / (rc_lp + dt);
    }

    fn reset(&mut self) {
        self.hp_state = 0.0;
        self.hp_prev_in = 0.0;
        self.lp_state = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let hp_out = flush_denormal(self.hp_alpha * (self.hp_state + input - self.hp_prev_in));
        self.hp_prev_in = input;
        self.hp_state = hp_out;
        let lp_out = flush_denormal(self.lp_state + self.lp_alpha * (hp_out - self.lp_state));
        self.lp_state = lp_out;
        lp_out
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeFollower {
    bandpass: SidechainBandpass,
    envelope: f64,
    rms_sq: f64,
    attack_coeff: f64,
    release_coeff: f64,
    rms_coeff: f64,
}

impl EnvelopeFollower {
    fn new(cfg: &AutoWahConfig) -> Self {
        let mut follower = Self {
            bandpass: SidechainBandpass::new(
                cfg.sidechain_low_hz,
                cfg.sidechain_high_hz,
                cfg.sample_rate_hz,
            ),
            envelope: 0.0,
            rms_sq: 0.0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            rms_coeff: 0.0,
        };
        follower.update_params(cfg);
        follower
    }

    fn update_params(&mut self, cfg: &AutoWahConfig) {
        self.bandpass.update_coeffs(
            cfg.sidechain_low_hz,
            cfg.sidechain_high_hz,
            cfg.sample_rate_hz,
        );
        self.attack_coeff = time_ms_to_coeff(cfg.attack_ms, cfg.sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(cfg.release_ms, cfg.sample_rate_hz);
        let rms_window_ms = clamp_f64(cfg.attack_ms * 0.5, 1.0, 25.0);
        self.rms_coeff = time_ms_to_coeff(rms_window_ms, cfg.sample_rate_hz);
    }

    fn reset(&mut self) {
        self.bandpass.reset();
        self.envelope = 0.0;
        self.rms_sq = 0.0;
    }

    fn process(&mut self, input: f64, mode: DetectionMode, sidechain_filter_enabled: bool) -> f64 {
        let conditioned = if sidechain_filter_enabled {
            self.bandpass.process(input)
        } else {
            input
        };
        let detected = match mode {
            DetectionMode::Peak => abs_f64(conditioned),
            DetectionMode::Rms => {
                let sq = conditioned * conditioned;
                self.rms_sq = flush_denormal(self.rms_sq + self.rms_coeff * (sq - self.rms_sq));
                sqrt_f64(self.rms_sq)
            }
        };
        let coeff = if detected > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope = flush_denormal(self.envelope + coeff * (detected - self.envelope));
        self.envelope
    }
}

#[derive(Debug, Clone, Copy)]
struct ZdfTptSvf {
    ic1eq: f64,
    ic2eq: f64,
}

impl ZdfTptSvf {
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

    fn process(
        &mut self,
        input: f64,
        cutoff_hz: f64,
        resonance_q: f64,
        drive: f64,
        sample_rate_hz: f64,
        mode: FilterMode,
    ) -> f64 {
        let max_safe = sample_rate_hz * NYQUIST_SAFETY_RATIO;
        let clamped_freq = clamp_f64(cutoff_hz, MIN_CUTOFF_HZ, max_safe);
        let clamped_q = clamp_f64(resonance_q, MIN_RESONANCE_Q, MAX_RESONANCE_Q);
        let g = tan_f64(PI * clamped_freq / sample_rate_hz);
        let k = 1.0 / clamped_q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let driven_in = if drive > 0.0 {
            soft_saturate(input, drive)
        } else {
            input
        };

        let v3 = driven_in - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;

        let next_ic1 = 2.0 * v1 - self.ic1eq;
        let next_ic2 = 2.0 * v2 - self.ic2eq;

        if drive > 0.0 {
            let feedback_drive = drive * 0.5;
            self.ic1eq = flush_denormal(soft_saturate(next_ic1, feedback_drive));
            self.ic2eq = flush_denormal(soft_saturate(next_ic2, feedback_drive * 0.5));
        } else {
            self.ic1eq = flush_denormal(next_ic1);
            self.ic2eq = flush_denormal(next_ic2);
        }

        if !self.ic1eq.is_finite() || !self.ic2eq.is_finite() {
            self.reset();
            return 0.0;
        }

        let out = match mode {
            FilterMode::LowPass => v2,
            FilterMode::BandPass => k * v1,
            FilterMode::HighPass => driven_in - k * v1 - v2,
            FilterMode::Notch => driven_in - k * v1,
        };
        flush_denormal(out)
    }
}

#[derive(Debug, Clone)]
pub struct EnvelopeFilterAutoWahDsp {
    config: AutoWahConfig,
    svf_left: ZdfTptSvf,
    svf_right: ZdfTptSvf,
    env_left: EnvelopeFollower,
    env_right: EnvelopeFollower,
    env_linked: EnvelopeFollower,
    min_freq_smoother: ParamSmoother,
    max_freq_smoother: ParamSmoother,
    q_smoother: ParamSmoother,
    drive_smoother: ParamSmoother,
    threshold_smoother: ParamSmoother,
    sensitivity_smoother: ParamSmoother,
    input_gain_smoother: ParamSmoother,
    output_gain_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    telemetry: AutoWahTelemetry,
}

impl EnvelopeFilterAutoWahDsp {
    pub fn new(config: AutoWahConfig) -> Result<Self, AutoWahError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let sm = config.smoothing_ms;
        let init_cutoff = compute_sweep_cutoff_hz(
            0.0,
            config.min_freq_hz,
            config.max_freq_hz,
            config.sweep_direction,
            config.invert_polarity,
            sr,
        );
        Ok(Self {
            svf_left: ZdfTptSvf::new(),
            svf_right: ZdfTptSvf::new(),
            env_left: EnvelopeFollower::new(&config),
            env_right: EnvelopeFollower::new(&config),
            env_linked: EnvelopeFollower::new(&config),
            min_freq_smoother: ParamSmoother::new(config.min_freq_hz, sm, sr),
            max_freq_smoother: ParamSmoother::new(config.max_freq_hz, sm, sr),
            q_smoother: ParamSmoother::new(config.resonance_q, sm, sr),
            drive_smoother: ParamSmoother::new(config.resonance_drive, sm, sr),
            threshold_smoother: ParamSmoother::new(db_to_linear(config.threshold_db), sm, sr),
            sensitivity_smoother: ParamSmoother::new(config.sensitivity, sm, sr),
            input_gain_smoother: ParamSmoother::new(db_to_linear(config.input_gain_db), sm, sr),
            output_gain_smoother: ParamSmoother::new(db_to_linear(config.output_gain_db), sm, sr),
            mix_smoother: ParamSmoother::new(config.dry_wet_mix, sm, sr),
            telemetry: AutoWahTelemetry {
                envelope_left: 0.0,
                envelope_right: 0.0,
                envelope_linked: 0.0,
                cutoff_hz_left: init_cutoff,
                cutoff_hz_right: init_cutoff,
                clip_count: 0,
                sanitized_non_finite_count: 0,
                samples_processed: 0,
            },
            config,
        })
    }

    pub fn from_preset(preset: AutoWahPreset, sample_rate_hz: f64) -> Result<Self, AutoWahError> {
        let cfg = AutoWahConfig::from_preset(preset, sample_rate_hz)?;
        Self::new(cfg)
    }

    pub fn config(&self) -> AutoWahConfig {
        self.config
    }

    pub fn telemetry(&self) -> AutoWahTelemetry {
        self.telemetry
    }

    pub fn update_config(&mut self, config: AutoWahConfig) -> Result<(), AutoWahError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let sm = config.smoothing_ms;
        self.config = config;
        self.env_left.update_params(&config);
        self.env_right.update_params(&config);
        self.env_linked.update_params(&config);
        self.min_freq_smoother
            .set_target(config.min_freq_hz, sm, sr);
        self.max_freq_smoother
            .set_target(config.max_freq_hz, sm, sr);
        self.q_smoother.set_target(config.resonance_q, sm, sr);
        self.drive_smoother
            .set_target(config.resonance_drive, sm, sr);
        self.threshold_smoother
            .set_target(db_to_linear(config.threshold_db), sm, sr);
        self.sensitivity_smoother
            .set_target(config.sensitivity, sm, sr);
        self.input_gain_smoother
            .set_target(db_to_linear(config.input_gain_db), sm, sr);
        self.output_gain_smoother
            .set_target(db_to_linear(config.output_gain_db), sm, sr);
        self.mix_smoother.set_target(config.dry_wet_mix, sm, sr);
        Ok(())
    }

    pub fn apply_preset(&mut self, preset: AutoWahPreset) -> Result<(), AutoWahError> {
        let cfg = AutoWahConfig::from_preset(preset, self.config.sample_rate_hz)?;
        self.update_config(cfg)
    }

    pub fn reset(&mut self) {
        self.svf_left.reset();
        self.svf_right.reset();
        self.env_left.reset();
        self.env_right.reset();
        self.env_linked.reset();
        self.min_freq_smoother
            .reset_immediate(self.config.min_freq_hz);
        self.max_freq_smoother
            .reset_immediate(self.config.max_freq_hz);
        self.q_smoother.reset_immediate(self.config.resonance_q);
        self.drive_smoother
            .reset_immediate(self.config.resonance_drive);
        self.threshold_smoother
            .reset_immediate(db_to_linear(self.config.threshold_db));
        self.sensitivity_smoother
            .reset_immediate(self.config.sensitivity);
        self.input_gain_smoother
            .reset_immediate(db_to_linear(self.config.input_gain_db));
        self.output_gain_smoother
            .reset_immediate(db_to_linear(self.config.output_gain_db));
        self.mix_smoother.reset_immediate(self.config.dry_wet_mix);
        let init_cutoff = compute_sweep_cutoff_hz(
            0.0,
            self.config.min_freq_hz,
            self.config.max_freq_hz,
            self.config.sweep_direction,
            self.config.invert_polarity,
            self.config.sample_rate_hz,
        );
        self.telemetry = AutoWahTelemetry {
            envelope_left: 0.0,
            envelope_right: 0.0,
            envelope_linked: 0.0,
            cutoff_hz_left: init_cutoff,
            cutoff_hz_right: init_cutoff,
            clip_count: 0,
            sanitized_non_finite_count: 0,
            samples_processed: 0,
        };
    }

    pub fn process_mono(&mut self, input: f64) -> f64 {
        let (out_l, _) = self.process_stereo(input, input);
        out_l
    }

    pub fn process_stereo_checked(
        &mut self,
        left: f64,
        right: f64,
    ) -> Result<(f64, f64), AutoWahError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(AutoWahError::NonFiniteInput);
        }
        Ok(self.process_stereo(left, right))
    }

    pub fn process_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let clean_l = self.sanitize_input(left);
        let clean_r = self.sanitize_input(right);

        let min_f = self.min_freq_smoother.next();
        let max_f = max_f64(self.max_freq_smoother.next(), min_f);
        let q = self.q_smoother.next();
        let drive = self.drive_smoother.next();
        let threshold_lin = self.threshold_smoother.next();
        let sensitivity = self.sensitivity_smoother.next();
        let in_gain = self.input_gain_smoother.next();
        let out_gain = self.output_gain_smoother.next();
        let mix = clamp_f64(self.mix_smoother.next(), 0.0, 1.0);

        let dry_l = clean_l * in_gain;
        let dry_r = clean_r * in_gain;

        let sc_enabled = self.config.sidechain_filter_enabled;
        let det_mode = self.config.detection_mode;

        let (env_l, env_r, env_link, cutoff_l, cutoff_r) = match self.config.stereo_mode {
            StereoMode::Linked => {
                let sc_in = if abs_f64(dry_l) >= abs_f64(dry_r) {
                    dry_l
                } else {
                    dry_r
                };
                let env_val = self.env_linked.process(sc_in, det_mode, sc_enabled);
                let mod_amt = compute_modulation_amount(env_val, threshold_lin, sensitivity);
                let cutoff = compute_sweep_cutoff_hz(
                    mod_amt,
                    min_f,
                    max_f,
                    self.config.sweep_direction,
                    self.config.invert_polarity,
                    self.config.sample_rate_hz,
                );
                (env_val, env_val, env_val, cutoff, cutoff)
            }
            StereoMode::DualIndependent => {
                let el = self.env_left.process(dry_l, det_mode, sc_enabled);
                let er = self.env_right.process(dry_r, det_mode, sc_enabled);
                let mod_l = compute_modulation_amount(el, threshold_lin, sensitivity);
                let mod_r = compute_modulation_amount(er, threshold_lin, sensitivity);
                let cl = compute_sweep_cutoff_hz(
                    mod_l,
                    min_f,
                    max_f,
                    self.config.sweep_direction,
                    self.config.invert_polarity,
                    self.config.sample_rate_hz,
                );
                let cr = compute_sweep_cutoff_hz(
                    mod_r,
                    min_f,
                    max_f,
                    self.config.sweep_direction,
                    self.config.invert_polarity,
                    self.config.sample_rate_hz,
                );
                (el, er, max_f64(el, er), cl, cr)
            }
        };

        let wet_l = self.svf_left.process(
            dry_l,
            cutoff_l,
            q,
            drive,
            self.config.sample_rate_hz,
            self.config.filter_mode,
        );
        let wet_r = self.svf_right.process(
            dry_r,
            cutoff_r,
            q,
            drive,
            self.config.sample_rate_hz,
            self.config.filter_mode,
        );

        let mixed_l = flush_denormal((dry_l * (1.0 - mix) + wet_l * mix) * out_gain);
        let mixed_r = flush_denormal((dry_r * (1.0 - mix) + wet_r * mix) * out_gain);

        let final_l = self.sanitize_and_count_clip(mixed_l);
        let final_r = self.sanitize_and_count_clip(mixed_r);

        self.telemetry.envelope_left = env_l;
        self.telemetry.envelope_right = env_r;
        self.telemetry.envelope_linked = env_link;
        self.telemetry.cutoff_hz_left = cutoff_l;
        self.telemetry.cutoff_hz_right = cutoff_r;
        self.telemetry.samples_processed = self.telemetry.samples_processed.saturating_add(1);

        (final_l, final_r)
    }

    pub fn process_stereo_buffer(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), AutoWahError> {
        if left.len() != right.len() {
            return Err(AutoWahError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_stereo(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    fn sanitize_input(&mut self, sample: f64) -> f64 {
        if !sample.is_finite() {
            self.telemetry.sanitized_non_finite_count =
                self.telemetry.sanitized_non_finite_count.saturating_add(1);
            return 0.0;
        }
        flush_denormal(sample)
    }

    fn sanitize_and_count_clip(&mut self, sample: f64) -> f64 {
        if !sample.is_finite() {
            self.telemetry.sanitized_non_finite_count =
                self.telemetry.sanitized_non_finite_count.saturating_add(1);
            return 0.0;
        }
        if abs_f64(sample) > 1.0 {
            self.telemetry.clip_count = self.telemetry.clip_count.saturating_add(1);
        }
        flush_denormal(sample)
    }
}

pub fn compute_modulation_amount(envelope: f64, threshold_linear: f64, sensitivity: f64) -> f64 {
    if !envelope.is_finite() || envelope <= threshold_linear {
        return 0.0;
    }
    let excess = envelope - threshold_linear;
    clamp_f64(excess * sensitivity, 0.0, 1.0)
}

pub fn compute_sweep_cutoff_hz(
    mod_amount: f64,
    min_freq_hz: f64,
    max_freq_hz: f64,
    direction: SweepDirection,
    invert_polarity: bool,
    sample_rate_hz: f64,
) -> f64 {
    let clamped_mod = clamp_f64(mod_amount, 0.0, 1.0);
    let is_down = matches!(direction, SweepDirection::Down) ^ invert_polarity;
    let pos = if is_down {
        1.0 - clamped_mod
    } else {
        clamped_mod
    };
    let ratio = max_f64(max_freq_hz / max_f64(min_freq_hz, MIN_CUTOFF_HZ), 1.0);
    let raw_hz = min_freq_hz * exp_f64(pos * ln_f64(ratio));
    let max_safe = sample_rate_hz * NYQUIST_SAFETY_RATIO;
    clamp_f64(raw_hz, MIN_CUTOFF_HZ, max_safe)
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 1.0;
    }
    let samples = time_ms * 0.001 * sample_rate_hz;
    if samples <= 0.0 {
        return 1.0;
    }
    clamp_f64(1.0 - exp_f64(-1.0 / samples), 0.0, 1.0)
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

fn soft_saturate(x: f64, drive: f64) -> f64 {
    if drive <= 0.0 {
        return x;
    }
    let gain = 1.0 + drive;
    tanh_f64(x * gain) / gain
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1);
    let mut y = f64::from_bits(approx_bits);
    let mut iter = 0;
    while iter < 6 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x < -708.0 {
        return 0.0;
    }
    if x > 709.0 {
        return f64::MAX;
    }
    let scaled = x / LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64;
    let exp_unbiased = exp_raw - 1023;
    let mantissa_bits = (bits & 0x000f_ffff_ffff_ffff_u64) | 0x3ff0_0000_0000_0000_u64;
    let mut m = f64::from_bits(mantissa_bits);
    let mut k = exp_unbiased;
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        k += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut p = u;
    let mut sum = 0.0;
    let mut denom = 1.0;
    let mut step = 0;
    while step < 12 {
        sum += p / denom;
        p *= u2;
        denom += 2.0;
        step += 1;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let q_float = x / FRAC_PI_2;
    let q = if q_float >= 0.0 {
        (q_float + 0.5) as i64
    } else {
        (q_float - 0.5) as i64
    };
    let r = x - (q as f64) * FRAC_PI_2;
    let r2 = r * r;

    let mut s_term = r;
    let mut s_sum = r;
    let mut c_term = 1.0;
    let mut c_sum = 1.0;
    let mut n = 1;
    while n <= 7 {
        let d_s = ((2 * n) * (2 * n + 1)) as f64;
        s_term = -s_term * r2 / d_s;
        s_sum += s_term;

        let d_c = ((2 * n - 1) * (2 * n)) as f64;
        c_term = -c_term * r2 / d_c;
        c_sum += c_term;
        n += 1;
    }

    match q.rem_euclid(4) {
        0 => (s_sum, c_sum),
        1 => (c_sum, -s_sum),
        2 => (-s_sum, -c_sum),
        _ => (-c_sum, s_sum),
    }
}

fn tan_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -FRAC_PI_2 + 1.0e-5, FRAC_PI_2 - 1.0e-5);
    let (s, c) = sin_cos_f64(clamped);
    if abs_f64(c) < 1.0e-12 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0 } else { -1.0 };
    }
    if x >= 18.0 {
        return 1.0;
    }
    if x <= -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

#[cfg(test)]
mod tests;
