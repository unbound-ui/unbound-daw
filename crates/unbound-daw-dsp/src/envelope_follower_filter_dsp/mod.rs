use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const LN_2_F64: f64 = core::f64::consts::LN_2;
const SQRT_2_F64: f64 = core::f64::consts::SQRT_2;
const FRAC_1_SQRT_2_F64: f64 = core::f64::consts::FRAC_1_SQRT_2;
const FRAC_PI_2_F64: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4_F64: f64 = core::f64::consts::FRAC_PI_4;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_FLOOR_HZ: f64 = 10.0;
const MAX_NYQUIST_RATIO: f64 = 0.48;
const MIN_RESONANCE: f64 = 0.05;
const MAX_RESONANCE: f64 = 0.99;
const MIN_ENV_TIME_MS: f64 = 0.1;
const MAX_ENV_TIME_MS: f64 = 5_000.0;
const MIN_SENSITIVITY: f64 = 0.0;
const MAX_SENSITIVITY: f64 = 12.0;
const MAX_MOD_DEPTH_OCTAVES: f64 = 8.0;
const MAX_DRIVE_DB: f64 = 24.0;
const MAX_SIDECHAIN_HPF_HZ: f64 = 12_000.0;
const MIN_ZDF_DAMPING: f64 = 0.02;
const DENORMAL_FLOOR: f64 = 1.0e-24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeFilterError {
    InvalidSampleRate,
    InvalidCutoffRange,
    InvalidResonance,
    InvalidEnvelopeTime,
    InvalidSensitivity,
    InvalidModDepth,
    InvalidDrive,
    InvalidDryWet,
    InvalidSidechainHpf,
    InvalidChannelCount,
}

impl EnvelopeFilterError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCutoffRange => {
                "截止频率必须为有限正数且满足下限不大于上限并低于奈奎斯特频率"
            }
            Self::InvalidResonance => "共振系数必须为有限数值且位于 0.05 至 0.99 之间",
            Self::InvalidEnvelopeTime => {
                "起振与释放时间必须为有限数值且位于 0.1 ms 至 5000 ms 之间"
            }
            Self::InvalidSensitivity => "灵敏度必须为有限数值且位于 0.0 至 12.0 之间",
            Self::InvalidModDepth => "包络调制深度必须为有限数值且位于 -8.0 至 8.0 八度之间",
            Self::InvalidDrive => "输入驱动必须为有限数值且位于 0.0 至 24.0 dB 之间",
            Self::InvalidDryWet => "干湿比必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidSidechainHpf => "侧链高通频率必须为有限数值且位于 0 Hz 至 12000 Hz 之间",
            Self::InvalidChannelCount => "声道数必须为 1 或 2",
        }
    }
}

impl fmt::Display for EnvelopeFilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    LowPass,
    HighPass,
    BandPass,
    Notch,
    LowPass24,
}

impl FilterMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::LowPass => "低通 12 dB/倍频程",
            Self::HighPass => "高通 12 dB/倍频程",
            Self::BandPass => "带通 12 dB/倍频程",
            Self::Notch => "陷波 12 dB/倍频程",
            Self::LowPass24 => "低通 24 dB/倍频程",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

impl DetectorMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Peak => "峰值包络",
            Self::Rms => "均方根包络",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerSource {
    Internal,
    ExternalSidechain,
}

impl TriggerSource {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Internal => "内部音频触发",
            Self::ExternalSidechain => "外部侧链触发",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelLinkMode {
    LinkedStereo,
    DualMono,
}

impl ChannelLinkMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::LinkedStereo => "立体声联动",
            Self::DualMono => "双单声道独立",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterPreset {
    FunkAutoWah,
    SynthSubSweep,
    VocalFormantGate,
    DrumPunchFilter,
    GentleDynamicTone,
}

impl FilterPreset {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::FunkAutoWah => "放克自动哇音",
            Self::SynthSubSweep => "合成器低频扫频",
            Self::VocalFormantGate => "人声动态明暗",
            Self::DrumPunchFilter => "鼓组瞬态滤波",
            Self::GentleDynamicTone => "柔和动态音色",
        }
    }

    pub fn to_config(&self, sample_rate: f64) -> EnvelopeFilterConfig {
        let mut cfg = EnvelopeFilterConfig::default_for_rate(sample_rate);
        match self {
            Self::FunkAutoWah => {
                cfg.mode = FilterMode::BandPass;
                cfg.detector_mode = DetectorMode::Peak;
                cfg.base_cutoff_hz = 280.0;
                cfg.resonance = 0.78;
                cfg.attack_ms = 4.0;
                cfg.release_ms = 95.0;
                cfg.sensitivity = 3.2;
                cfg.mod_depth_octaves = 4.2;
                cfg.drive_db = 3.0;
                cfg.dry_wet = 1.0;
                cfg.sidechain_hpf_hz = 120.0;
            }
            Self::SynthSubSweep => {
                cfg.mode = FilterMode::LowPass24;
                cfg.detector_mode = DetectorMode::Peak;
                cfg.base_cutoff_hz = 120.0;
                cfg.resonance = 0.65;
                cfg.attack_ms = 6.0;
                cfg.release_ms = 240.0;
                cfg.sensitivity = 2.8;
                cfg.mod_depth_octaves = 5.5;
                cfg.drive_db = 4.5;
                cfg.dry_wet = 1.0;
                cfg.sidechain_hpf_hz = 40.0;
            }
            Self::VocalFormantGate => {
                cfg.mode = FilterMode::LowPass;
                cfg.detector_mode = DetectorMode::Rms;
                cfg.base_cutoff_hz = 650.0;
                cfg.resonance = 0.35;
                cfg.attack_ms = 12.0;
                cfg.release_ms = 180.0;
                cfg.sensitivity = 2.0;
                cfg.mod_depth_octaves = 3.0;
                cfg.drive_db = 0.0;
                cfg.dry_wet = 0.75;
                cfg.sidechain_hpf_hz = 180.0;
            }
            Self::DrumPunchFilter => {
                cfg.mode = FilterMode::LowPass;
                cfg.detector_mode = DetectorMode::Peak;
                cfg.base_cutoff_hz = 420.0;
                cfg.resonance = 0.52;
                cfg.attack_ms = 1.5;
                cfg.release_ms = 70.0;
                cfg.sensitivity = 3.5;
                cfg.mod_depth_octaves = 4.5;
                cfg.drive_db = 2.5;
                cfg.dry_wet = 0.85;
                cfg.sidechain_hpf_hz = 90.0;
            }
            Self::GentleDynamicTone => {
                cfg.mode = FilterMode::HighPass;
                cfg.detector_mode = DetectorMode::Rms;
                cfg.base_cutoff_hz = 160.0;
                cfg.resonance = 0.25;
                cfg.attack_ms = 25.0;
                cfg.release_ms = 320.0;
                cfg.sensitivity = 1.5;
                cfg.mod_depth_octaves = -1.8;
                cfg.drive_db = 0.0;
                cfg.dry_wet = 0.5;
                cfg.sidechain_hpf_hz = 60.0;
            }
        }
        cfg
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeFilterConfig {
    pub sample_rate: f64,
    pub mode: FilterMode,
    pub detector_mode: DetectorMode,
    pub trigger_source: TriggerSource,
    pub link_mode: ChannelLinkMode,
    pub base_cutoff_hz: f64,
    pub min_cutoff_hz: f64,
    pub max_cutoff_hz: f64,
    pub resonance: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub sensitivity: f64,
    pub mod_depth_octaves: f64,
    pub drive_db: f64,
    pub dry_wet: f64,
    pub sidechain_hpf_hz: f64,
}

impl EnvelopeFilterConfig {
    pub fn default_for_rate(sample_rate: f64) -> Self {
        let nyquist_limit = if sample_rate.is_finite() && sample_rate > 0.0 {
            (sample_rate * MAX_NYQUIST_RATIO).min(18_000.0)
        } else {
            18_000.0
        };
        Self {
            sample_rate,
            mode: FilterMode::LowPass,
            detector_mode: DetectorMode::Peak,
            trigger_source: TriggerSource::Internal,
            link_mode: ChannelLinkMode::LinkedStereo,
            base_cutoff_hz: 320.0,
            min_cutoff_hz: 30.0,
            max_cutoff_hz: nyquist_limit.max(40.0),
            resonance: 0.45,
            attack_ms: 8.0,
            release_ms: 140.0,
            sensitivity: 2.5,
            mod_depth_octaves: 4.0,
            drive_db: 0.0,
            dry_wet: 1.0,
            sidechain_hpf_hz: 80.0,
        }
    }

    pub fn validate(&self) -> Result<(), EnvelopeFilterError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE_HZ
            || self.sample_rate > MAX_SAMPLE_RATE_HZ
        {
            return Err(EnvelopeFilterError::InvalidSampleRate);
        }
        let max_allowed_hz = self.sample_rate * MAX_NYQUIST_RATIO;
        if !self.base_cutoff_hz.is_finite()
            || !self.min_cutoff_hz.is_finite()
            || !self.max_cutoff_hz.is_finite()
            || self.min_cutoff_hz < MIN_CUTOFF_FLOOR_HZ
            || self.max_cutoff_hz > max_allowed_hz
            || self.min_cutoff_hz > self.max_cutoff_hz
            || self.base_cutoff_hz < MIN_CUTOFF_FLOOR_HZ
            || self.base_cutoff_hz > max_allowed_hz
        {
            return Err(EnvelopeFilterError::InvalidCutoffRange);
        }
        if !self.resonance.is_finite()
            || self.resonance < MIN_RESONANCE
            || self.resonance > MAX_RESONANCE
        {
            return Err(EnvelopeFilterError::InvalidResonance);
        }
        if !self.attack_ms.is_finite()
            || !self.release_ms.is_finite()
            || self.attack_ms < MIN_ENV_TIME_MS
            || self.attack_ms > MAX_ENV_TIME_MS
            || self.release_ms < MIN_ENV_TIME_MS
            || self.release_ms > MAX_ENV_TIME_MS
        {
            return Err(EnvelopeFilterError::InvalidEnvelopeTime);
        }
        if !self.sensitivity.is_finite()
            || self.sensitivity < MIN_SENSITIVITY
            || self.sensitivity > MAX_SENSITIVITY
        {
            return Err(EnvelopeFilterError::InvalidSensitivity);
        }
        if !self.mod_depth_octaves.is_finite()
            || self.mod_depth_octaves < -MAX_MOD_DEPTH_OCTAVES
            || self.mod_depth_octaves > MAX_MOD_DEPTH_OCTAVES
        {
            return Err(EnvelopeFilterError::InvalidModDepth);
        }
        if !self.drive_db.is_finite() || self.drive_db < 0.0 || self.drive_db > MAX_DRIVE_DB {
            return Err(EnvelopeFilterError::InvalidDrive);
        }
        if !self.dry_wet.is_finite() || self.dry_wet < 0.0 || self.dry_wet > 1.0 {
            return Err(EnvelopeFilterError::InvalidDryWet);
        }
        if !self.sidechain_hpf_hz.is_finite()
            || self.sidechain_hpf_hz < 0.0
            || self.sidechain_hpf_hz > MAX_SIDECHAIN_HPF_HZ
            || self.sidechain_hpf_hz >= max_allowed_hz
        {
            return Err(EnvelopeFilterError::InvalidSidechainHpf);
        }
        Ok(())
    }
}

impl Default for EnvelopeFilterConfig {
    fn default() -> Self {
        Self::default_for_rate(48_000.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeFilterTelemetry {
    pub envelope_level: f64,
    pub current_cutoff_left_hz: f64,
    pub current_cutoff_right_hz: f64,
    pub peak_input_abs: f64,
    pub peak_output_abs: f64,
    pub clipped_samples: u64,
    pub processed_frames: u64,
}

impl Default for EnvelopeFilterTelemetry {
    fn default() -> Self {
        Self {
            envelope_level: 0.0,
            current_cutoff_left_hz: 320.0,
            current_cutoff_right_hz: 320.0,
            peak_input_abs: 0.0,
            peak_output_abs: 0.0,
            clipped_samples: 0,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHpf {
    coeff: f64,
    prev_in: f64,
    prev_out: f64,
    enabled: bool,
}

impl OnePoleHpf {
    fn new(cutoff_hz: f64, sample_rate: f64) -> Self {
        let mut hpf = Self {
            coeff: 0.0,
            prev_in: 0.0,
            prev_out: 0.0,
            enabled: false,
        };
        hpf.configure(cutoff_hz, sample_rate);
        hpf
    }

    fn configure(&mut self, cutoff_hz: f64, sample_rate: f64) {
        if cutoff_hz <= 0.0 || sample_rate <= 0.0 {
            self.enabled = false;
            self.coeff = 0.0;
            return;
        }
        self.enabled = true;
        let rc = 1.0 / (2.0 * PI_F64 * cutoff_hz);
        let dt = 1.0 / sample_rate;
        self.coeff = rc / (rc + dt);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let input = sanitize_sample(x);
        if !self.enabled {
            return input;
        }
        let y = self.coeff * (self.prev_out + input - self.prev_in);
        let clean_y = flush_denormal(sanitize_sample(y));
        self.prev_in = input;
        self.prev_out = clean_y;
        clean_y
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeDetector {
    attack_coeff: f64,
    release_coeff: f64,
    state: f64,
    mode: DetectorMode,
}

impl EnvelopeDetector {
    fn new(attack_ms: f64, release_ms: f64, sample_rate: f64, mode: DetectorMode) -> Self {
        let mut det = Self {
            attack_coeff: 0.0,
            release_coeff: 0.0,
            state: 0.0,
            mode,
        };
        det.configure(attack_ms, release_ms, sample_rate, mode);
        det
    }

    fn configure(&mut self, attack_ms: f64, release_ms: f64, sample_rate: f64, mode: DetectorMode) {
        self.mode = mode;
        let atk_s = (attack_ms * 0.001).max(1.0e-5);
        let rel_s = (release_ms * 0.001).max(1.0e-5);
        self.attack_coeff = exp_f64(-1.0 / (atk_s * sample_rate));
        self.release_coeff = exp_f64(-1.0 / (rel_s * sample_rate));
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_sample(input);
        let target = match self.mode {
            DetectorMode::Peak => x.abs(),
            DetectorMode::Rms => {
                let sq = x * x;
                sq.min(64.0)
            }
        };
        let coeff = if target > self.state {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let next = coeff * self.state + (1.0 - coeff) * target;
        self.state = flush_denormal(sanitize_sample(next)).max(0.0);
        match self.mode {
            DetectorMode::Peak => self.state,
            DetectorMode::Rms => sqrt_f64(self.state),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ZdfSvf {
    ic1eq: f64,
    ic2eq: f64,
}

impl ZdfSvf {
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
        sample_rate: f64,
        resonance: f64,
        mode: FilterMode,
    ) -> f64 {
        let v0 = sanitize_sample(input);
        let max_fc = sample_rate * MAX_NYQUIST_RATIO;
        let fc = cutoff_hz.clamp(MIN_CUTOFF_FLOOR_HZ, max_fc);
        let g = tan_f64(PI_F64 * fc / sample_rate);
        let k = (2.0 - 2.0 * resonance.clamp(MIN_RESONANCE, MAX_RESONANCE)).max(MIN_ZDF_DAMPING);
        let denom = 1.0 + g * (g + k);
        let a1 = 1.0 / denom;
        let a2 = g * a1;
        let a3 = g * a2;

        let v3 = v0 - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;

        self.ic1eq = flush_denormal(sanitize_sample(2.0 * v1 - self.ic1eq));
        self.ic2eq = flush_denormal(sanitize_sample(2.0 * v2 - self.ic2eq));

        let out = match mode {
            FilterMode::LowPass | FilterMode::LowPass24 => v2,
            FilterMode::BandPass => v1,
            FilterMode::HighPass => v0 - k * v1 - v2,
            FilterMode::Notch => v0 - k * v1,
        };
        sanitize_sample(out)
    }
}

#[derive(Debug, Clone)]
pub struct EnvelopeFollowerFilterDsp {
    config: EnvelopeFilterConfig,
    bypassed: bool,
    drive_gain: f64,
    sc_hpf_left: OnePoleHpf,
    sc_hpf_right: OnePoleHpf,
    det_left: EnvelopeDetector,
    det_right: EnvelopeDetector,
    svf_left_a: ZdfSvf,
    svf_left_b: ZdfSvf,
    svf_right_a: ZdfSvf,
    svf_right_b: ZdfSvf,
    telemetry: EnvelopeFilterTelemetry,
}

impl EnvelopeFollowerFilterDsp {
    pub fn new(config: EnvelopeFilterConfig) -> Result<Self, EnvelopeFilterError> {
        config.validate()?;
        let drive_gain = db_to_linear(config.drive_db);
        let mut telemetry = EnvelopeFilterTelemetry::default();
        telemetry.current_cutoff_left_hz = config.base_cutoff_hz;
        telemetry.current_cutoff_right_hz = config.base_cutoff_hz;
        Ok(Self {
            config,
            bypassed: false,
            drive_gain,
            sc_hpf_left: OnePoleHpf::new(config.sidechain_hpf_hz, config.sample_rate),
            sc_hpf_right: OnePoleHpf::new(config.sidechain_hpf_hz, config.sample_rate),
            det_left: EnvelopeDetector::new(
                config.attack_ms,
                config.release_ms,
                config.sample_rate,
                config.detector_mode,
            ),
            det_right: EnvelopeDetector::new(
                config.attack_ms,
                config.release_ms,
                config.sample_rate,
                config.detector_mode,
            ),
            svf_left_a: ZdfSvf::new(),
            svf_left_b: ZdfSvf::new(),
            svf_right_a: ZdfSvf::new(),
            svf_right_b: ZdfSvf::new(),
            telemetry,
        })
    }

    pub fn from_preset(
        preset: FilterPreset,
        sample_rate: f64,
    ) -> Result<Self, EnvelopeFilterError> {
        Self::new(preset.to_config(sample_rate))
    }

    pub fn config(&self) -> &EnvelopeFilterConfig {
        &self.config
    }

    pub fn update_config(
        &mut self,
        config: EnvelopeFilterConfig,
    ) -> Result<(), EnvelopeFilterError> {
        config.validate()?;
        self.config = config;
        self.drive_gain = db_to_linear(config.drive_db);
        self.sc_hpf_left
            .configure(config.sidechain_hpf_hz, config.sample_rate);
        self.sc_hpf_right
            .configure(config.sidechain_hpf_hz, config.sample_rate);
        self.det_left.configure(
            config.attack_ms,
            config.release_ms,
            config.sample_rate,
            config.detector_mode,
        );
        self.det_right.configure(
            config.attack_ms,
            config.release_ms,
            config.sample_rate,
            config.detector_mode,
        );
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn reset(&mut self) {
        self.sc_hpf_left.reset();
        self.sc_hpf_right.reset();
        self.det_left.reset();
        self.det_right.reset();
        self.svf_left_a.reset();
        self.svf_left_b.reset();
        self.svf_right_a.reset();
        self.svf_right_b.reset();
        self.telemetry = EnvelopeFilterTelemetry {
            envelope_level: 0.0,
            current_cutoff_left_hz: self.config.base_cutoff_hz,
            current_cutoff_right_hz: self.config.base_cutoff_hz,
            peak_input_abs: 0.0,
            peak_output_abs: 0.0,
            clipped_samples: 0,
            processed_frames: 0,
        };
    }

    pub fn telemetry(&self) -> EnvelopeFilterTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry.peak_input_abs = 0.0;
        self.telemetry.peak_output_abs = 0.0;
        self.telemetry.clipped_samples = 0;
        self.telemetry.processed_frames = 0;
    }

    pub fn compute_modulated_cutoff_hz(&self, env: f64) -> f64 {
        let clamped_env = sanitize_sample(env).clamp(0.0, 1.0);
        let octaves = clamped_env * self.config.mod_depth_octaves;
        let modulated = self.config.base_cutoff_hz * pow2_f64(octaves);
        let max_nyquist = self.config.sample_rate * MAX_NYQUIST_RATIO;
        let upper = self.config.max_cutoff_hz.min(max_nyquist);
        let lower = self.config.min_cutoff_hz.clamp(MIN_CUTOFF_FLOOR_HZ, upper);
        sanitize_sample(modulated).clamp(lower, upper)
    }

    pub fn process_sample_mono(&mut self, input: f64, sidechain: f64) -> f64 {
        let dry = sanitize_sample(input);
        let in_abs = dry.abs();
        if in_abs > self.telemetry.peak_input_abs {
            self.telemetry.peak_input_abs = in_abs;
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        if self.bypassed {
            if in_abs > self.telemetry.peak_output_abs {
                self.telemetry.peak_output_abs = in_abs;
            }
            return dry;
        }

        let sc_raw = match self.config.trigger_source {
            TriggerSource::Internal => dry,
            TriggerSource::ExternalSidechain => sanitize_sample(sidechain),
        };
        let sc_filtered = self.sc_hpf_left.process(sc_raw);
        let env_raw = self.det_left.process(sc_filtered) * self.config.sensitivity;
        let env = sanitize_sample(env_raw).clamp(0.0, 1.0);
        let cutoff_hz = self.compute_modulated_cutoff_hz(env);

        let driven = apply_drive(dry, self.drive_gain, self.config.drive_db);
        let mut wet = self.svf_left_a.process(
            driven,
            cutoff_hz,
            self.config.sample_rate,
            self.config.resonance,
            self.config.mode,
        );
        if self.config.mode == FilterMode::LowPass24 {
            wet = self.svf_left_b.process(
                wet,
                cutoff_hz,
                self.config.sample_rate,
                self.config.resonance,
                FilterMode::LowPass,
            );
        }

        let mix = self.config.dry_wet;
        let out = sanitize_sample(dry * (1.0 - mix) + wet * mix);
        let out_abs = out.abs();
        if out_abs > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = out_abs;
        }
        if out_abs > 1.0 {
            self.telemetry.clipped_samples = self.telemetry.clipped_samples.saturating_add(1);
        }
        self.telemetry.envelope_level = env;
        self.telemetry.current_cutoff_left_hz = cutoff_hz;
        self.telemetry.current_cutoff_right_hz = cutoff_hz;
        out
    }

    pub fn process_frame_stereo(
        &mut self,
        left: f64,
        right: f64,
        sc_left: f64,
        sc_right: f64,
    ) -> (f64, f64) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        let in_abs = dry_l.abs().max(dry_r.abs());
        if in_abs > self.telemetry.peak_input_abs {
            self.telemetry.peak_input_abs = in_abs;
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        if self.bypassed {
            if in_abs > self.telemetry.peak_output_abs {
                self.telemetry.peak_output_abs = in_abs;
            }
            return (dry_l, dry_r);
        }

        let (src_l, src_r) = match self.config.trigger_source {
            TriggerSource::Internal => (dry_l, dry_r),
            TriggerSource::ExternalSidechain => {
                (sanitize_sample(sc_left), sanitize_sample(sc_right))
            }
        };

        let sc_l = self.sc_hpf_left.process(src_l);
        let sc_r = self.sc_hpf_right.process(src_r);

        let (env_l, env_r) = match self.config.link_mode {
            ChannelLinkMode::LinkedStereo => {
                let mono_sc = if sc_l.abs() >= sc_r.abs() { sc_l } else { sc_r };
                let e = (self.det_left.process(mono_sc) * self.config.sensitivity).clamp(0.0, 1.0);
                (e, e)
            }
            ChannelLinkMode::DualMono => {
                let el = (self.det_left.process(sc_l) * self.config.sensitivity).clamp(0.0, 1.0);
                let er = (self.det_right.process(sc_r) * self.config.sensitivity).clamp(0.0, 1.0);
                (el, er)
            }
        };

        let cutoff_l = self.compute_modulated_cutoff_hz(env_l);
        let cutoff_r = self.compute_modulated_cutoff_hz(env_r);

        let driven_l = apply_drive(dry_l, self.drive_gain, self.config.drive_db);
        let driven_r = apply_drive(dry_r, self.drive_gain, self.config.drive_db);

        let mut wet_l = self.svf_left_a.process(
            driven_l,
            cutoff_l,
            self.config.sample_rate,
            self.config.resonance,
            self.config.mode,
        );
        let mut wet_r = self.svf_right_a.process(
            driven_r,
            cutoff_r,
            self.config.sample_rate,
            self.config.resonance,
            self.config.mode,
        );
        if self.config.mode == FilterMode::LowPass24 {
            wet_l = self.svf_left_b.process(
                wet_l,
                cutoff_l,
                self.config.sample_rate,
                self.config.resonance,
                FilterMode::LowPass,
            );
            wet_r = self.svf_right_b.process(
                wet_r,
                cutoff_r,
                self.config.sample_rate,
                self.config.resonance,
                FilterMode::LowPass,
            );
        }

        let mix = self.config.dry_wet;
        let out_l = sanitize_sample(dry_l * (1.0 - mix) + wet_l * mix);
        let out_r = sanitize_sample(dry_r * (1.0 - mix) + wet_r * mix);

        let out_abs = out_l.abs().max(out_r.abs());
        if out_abs > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = out_abs;
        }
        if out_l.abs() > 1.0 {
            self.telemetry.clipped_samples = self.telemetry.clipped_samples.saturating_add(1);
        }
        if out_r.abs() > 1.0 {
            self.telemetry.clipped_samples = self.telemetry.clipped_samples.saturating_add(1);
        }
        self.telemetry.envelope_level = env_l.max(env_r);
        self.telemetry.current_cutoff_left_hz = cutoff_l;
        self.telemetry.current_cutoff_right_hz = cutoff_r;
        (out_l, out_r)
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f64], sidechain: Option<&[f64]>) {
        for (i, sample) in buffer.iter_mut().enumerate() {
            let sc = sidechain.and_then(|s| s.get(i).copied()).unwrap_or(0.0);
            *sample = self.process_sample_mono(*sample, sc);
        }
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        sc_left: Option<&[f64]>,
        sc_right: Option<&[f64]>,
    ) {
        let len = left.len().min(right.len());
        for i in 0..len {
            let sl = sc_left.and_then(|s| s.get(i).copied()).unwrap_or(0.0);
            let sr = sc_right.and_then(|s| s.get(i).copied()).unwrap_or(0.0);
            let (ol, or) = self.process_frame_stereo(left[i], right[i], sl, sr);
            left[i] = ol;
            right[i] = or;
        }
    }

    pub fn process_stereo_f32_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        sc_left: Option<&[f32]>,
        sc_right: Option<&[f32]>,
    ) {
        let len = left.len().min(right.len());
        for i in 0..len {
            let sl = sc_left.and_then(|s| s.get(i).copied()).unwrap_or(0.0) as f64;
            let sr = sc_right.and_then(|s| s.get(i).copied()).unwrap_or(0.0) as f64;
            let (ol, or) = self.process_frame_stereo(left[i] as f64, right[i] as f64, sl, sr);
            left[i] = ol as f32;
            right[i] = or as f32;
        }
    }
}

fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

fn flush_denormal(x: f64) -> f64 {
    if x.abs() < DENORMAL_FLOOR { 0.0 } else { x }
}

fn apply_drive(input: f64, gain: f64, drive_db: f64) -> f64 {
    if drive_db <= 0.0 {
        return input;
    }
    tanh_f64(input * gain)
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * 0.115_129_254_649_702_29)
}

fn pow2_f64(x: f64) -> f64 {
    exp_f64(x * LN_2_F64)
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 5 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() {
            f64::from_bits(0x7fef_ffff_ffff_ffff)
        } else {
            0.0
        };
    }
    let clamped = x.clamp(-700.0, 700.0);
    let inv_ln2 = 1.442_695_040_888_963_4;
    let k_f = floor_nearest(clamped * inv_ln2);
    let k = k_f as i64;
    let r = clamped - k_f * LN_2_F64;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }

    let biased = k + 1023;
    if biased <= 0 {
        return 0.0;
    }
    if biased >= 2047 {
        return f64::from_bits(0x7fef_ffff_ffff_ffff);
    }
    let scale = f64::from_bits((biased as u64) << 52);
    sum * scale
}

fn floor_nearest(x: f64) -> f64 {
    if x >= 0.0 {
        (x + 0.5) as i64 as f64
    } else {
        (x - 0.5) as i64 as f64
    }
}

fn tanh_f64(x: f64) -> f64 {
    let v = sanitize_sample(x);
    if v > 10.0 {
        return 1.0;
    }
    if v < -10.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * v);
    (e2x - 1.0) / (e2x + 1.0)
}

fn sin_cos_small(r: f64) -> (f64, f64) {
    let r2 = r * r;
    let s = r
        * (1.0
            - r2 / 6.0
                * (1.0 - r2 / 20.0 * (1.0 - r2 / 42.0 * (1.0 - r2 / 72.0 * (1.0 - r2 / 110.0)))));
    let c = 1.0
        - r2 / 2.0 * (1.0 - r2 / 12.0 * (1.0 - r2 / 30.0 * (1.0 - r2 / 56.0 * (1.0 - r2 / 90.0))));
    (s, c)
}

fn tan_f64(x: f64) -> f64 {
    let v = x.clamp(1.0e-6, FRAC_PI_2_F64 - 1.0e-6);
    if v <= FRAC_PI_4_F64 {
        let (s, c) = sin_cos_small(v);
        s / c
    } else {
        let (s, c) = sin_cos_small(FRAC_PI_2_F64 - v);
        c / s
    }
}

#[allow(dead_code)]
fn unused_sqrt_consts_guard() -> f64 {
    SQRT_2_F64 + FRAC_1_SQRT_2_F64
}

#[cfg(test)]
mod tests;
