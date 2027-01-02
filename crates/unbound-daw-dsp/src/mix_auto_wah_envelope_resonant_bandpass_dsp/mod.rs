#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_LOW_FREQ_HZ: f64 = 40.0;
const MAX_LOW_FREQ_HZ: f64 = 4_000.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_Q: f64 = 0.5;
const MAX_Q: f64 = 20.0;
const MIN_ATTACK_MS: f64 = 0.5;
const MAX_ATTACK_MS: f64 = 250.0;
const MIN_RELEASE_MS: f64 = 5.0;
const MAX_RELEASE_MS: f64 = 2_000.0;
const MIN_SENSITIVITY: f64 = 0.1;
const MAX_SENSITIVITY: f64 = 10.0;
const MIN_THRESHOLD_DB: f64 = -60.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_DRIVE_DB: f64 = -12.0;
const MAX_DRIVE_DB: f64 = 24.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 12.0;
const SUBNORMAL_THRESHOLD: f64 = 1.0e-24;
const KNEE_DB: f64 = 6.0;
const LN2: f64 = core::f64::consts::LN_2;
const LN10: f64 = core::f64::consts::LN_10;
const PI: f64 = core::f64::consts::PI;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoWahError {
    InvalidSampleRate,
    InvalidMinFrequency,
    InvalidMaxFrequency,
    InvalidResonance,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidSensitivity,
    InvalidThresholdDb,
    InvalidDriveDb,
    InvalidMix,
    InvalidOutputTrimDb,
    InvalidChannelLayout,
    NonFiniteInput,
}

impl AutoWahError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidMinFrequency => "最小截止频率必须为有限值且位于 40 Hz 至 4000 Hz 之间",
            Self::InvalidMaxFrequency => {
                "最大截止频率必须为有限值，高于最小截止频率且不超过奈奎斯特安全上限"
            }
            Self::InvalidResonance => "谐振 Q 值必须为有限值且位于 0.5 至 20.0 之间",
            Self::InvalidAttackMs => "包络起音时间必须为有限值且位于 0.5 ms 至 250.0 ms 之间",
            Self::InvalidReleaseMs => "包络释音时间必须为有限值且位于 5.0 ms 至 2000.0 ms 之间",
            Self::InvalidSensitivity => "包络灵敏度必须为有限值且位于 0.1 至 10.0 之间",
            Self::InvalidThresholdDb => "包络门限必须为有限值且位于 -60.0 dB 至 0.0 dB 之间",
            Self::InvalidDriveDb => "输入激励增益必须为有限值且位于 -12.0 dB 至 24.0 dB 之间",
            Self::InvalidMix => "干湿混合比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => "输出微调增益必须为有限值且位于 -24.0 dB 至 12.0 dB 之间",
            Self::InvalidChannelLayout => "立体声左右声道缓冲长度必须一致",
            Self::NonFiniteInput => "检测到非有限音频输入样本",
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
pub enum FilterTopology {
    StateVariableBandpass,
    ResonantLowpass,
    FormantHighpass,
    NotchWah,
}

impl FilterTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StateVariableBandpass => "状态变量带通哇音",
            Self::ResonantLowpass => "谐振低通自动滤波",
            Self::FormantHighpass => "共振峰高通扫描",
            Self::NotchWah => "陷波相位哇音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepDirection {
    Up,
    Down,
}

impl SweepDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "正向升频扫描",
            Self::Down => "反向降频扫描",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeDetectorMode {
    Peak,
    Rms,
    Hybrid,
}

impl EnvelopeDetectorMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Peak => "峰值瞬态追踪",
            Self::Rms => "均方根平滑追踪",
            Self::Hybrid => "混合峰值均方根追踪",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelLinkMode {
    StereoLinked,
    DualMono,
}

impl ChannelLinkMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StereoLinked => "立体声包络联动",
            Self::DualMono => "双单声道独立追踪",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveSaturationMode {
    Clean,
    SoftTape,
    WarmTube,
}

impl DriveSaturationMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Clean => "纯净线性",
            Self::SoftTape => "磁带软饱和",
            Self::WarmTube => "电子管温暖饱和",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoWahConfig {
    pub sample_rate_hz: f32,
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    pub resonance_q: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub sensitivity: f32,
    pub threshold_db: f32,
    pub drive_db: f32,
    pub mix: f32,
    pub output_trim_db: f32,
    pub topology: FilterTopology,
    pub direction: SweepDirection,
    pub detector_mode: EnvelopeDetectorMode,
    pub link_mode: ChannelLinkMode,
    pub saturation_mode: DriveSaturationMode,
    pub bypass: bool,
}

impl Default for AutoWahConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            min_freq_hz: 250.0,
            max_freq_hz: 3_200.0,
            resonance_q: 5.5,
            attack_ms: 6.0,
            release_ms: 120.0,
            sensitivity: 2.5,
            threshold_db: -36.0,
            drive_db: 3.0,
            mix: 0.85,
            output_trim_db: 0.0,
            topology: FilterTopology::StateVariableBandpass,
            direction: SweepDirection::Up,
            detector_mode: EnvelopeDetectorMode::Hybrid,
            link_mode: ChannelLinkMode::StereoLinked,
            saturation_mode: DriveSaturationMode::SoftTape,
            bypass: false,
        }
    }
}

impl AutoWahConfig {
    pub fn validate(&self) -> Result<(), AutoWahError> {
        let sr = f64::from(self.sample_rate_hz);
        if !sr.is_finite() || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
            return Err(AutoWahError::InvalidSampleRate);
        }

        let min_f = f64::from(self.min_freq_hz);
        if !min_f.is_finite() || !(MIN_LOW_FREQ_HZ..=MAX_LOW_FREQ_HZ).contains(&min_f) {
            return Err(AutoWahError::InvalidMinFrequency);
        }

        let max_f = f64::from(self.max_freq_hz);
        let safe_nyquist = sr * MAX_NYQUIST_RATIO;
        if !max_f.is_finite() || max_f <= min_f || max_f > safe_nyquist {
            return Err(AutoWahError::InvalidMaxFrequency);
        }

        let q = f64::from(self.resonance_q);
        if !q.is_finite() || !(MIN_Q..=MAX_Q).contains(&q) {
            return Err(AutoWahError::InvalidResonance);
        }

        let atk = f64::from(self.attack_ms);
        if !atk.is_finite() || !(MIN_ATTACK_MS..=MAX_ATTACK_MS).contains(&atk) {
            return Err(AutoWahError::InvalidAttackMs);
        }

        let rel = f64::from(self.release_ms);
        if !rel.is_finite() || !(MIN_RELEASE_MS..=MAX_RELEASE_MS).contains(&rel) {
            return Err(AutoWahError::InvalidReleaseMs);
        }

        let sens = f64::from(self.sensitivity);
        if !sens.is_finite() || !(MIN_SENSITIVITY..=MAX_SENSITIVITY).contains(&sens) {
            return Err(AutoWahError::InvalidSensitivity);
        }

        let thr = f64::from(self.threshold_db);
        if !thr.is_finite() || !(MIN_THRESHOLD_DB..=MAX_THRESHOLD_DB).contains(&thr) {
            return Err(AutoWahError::InvalidThresholdDb);
        }

        let drv = f64::from(self.drive_db);
        if !drv.is_finite() || !(MIN_DRIVE_DB..=MAX_DRIVE_DB).contains(&drv) {
            return Err(AutoWahError::InvalidDriveDb);
        }

        let mix = f64::from(self.mix);
        if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
            return Err(AutoWahError::InvalidMix);
        }

        let trim = f64::from(self.output_trim_db);
        if !trim.is_finite() || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&trim) {
            return Err(AutoWahError::InvalidOutputTrimDb);
        }

        Ok(())
    }

    pub fn funk_guitar(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            min_freq_hz: 320.0,
            max_freq_hz: 2_800.0,
            resonance_q: 6.5,
            attack_ms: 4.0,
            release_ms: 95.0,
            sensitivity: 3.2,
            threshold_db: -34.0,
            drive_db: 4.0,
            mix: 0.9,
            output_trim_db: -1.5,
            topology: FilterTopology::StateVariableBandpass,
            direction: SweepDirection::Up,
            detector_mode: EnvelopeDetectorMode::Peak,
            link_mode: ChannelLinkMode::StereoLinked,
            saturation_mode: DriveSaturationMode::SoftTape,
            bypass: false,
        }
    }

    pub fn synth_bass_quack(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            min_freq_hz: 110.0,
            max_freq_hz: 1_900.0,
            resonance_q: 8.5,
            attack_ms: 8.0,
            release_ms: 160.0,
            sensitivity: 2.8,
            threshold_db: -30.0,
            drive_db: 6.0,
            mix: 1.0,
            output_trim_db: -3.0,
            topology: FilterTopology::ResonantLowpass,
            direction: SweepDirection::Up,
            detector_mode: EnvelopeDetectorMode::Hybrid,
            link_mode: ChannelLinkMode::StereoLinked,
            saturation_mode: DriveSaturationMode::WarmTube,
            bypass: false,
        }
    }

    pub fn reverse_swell(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            min_freq_hz: 200.0,
            max_freq_hz: 3_600.0,
            resonance_q: 4.5,
            attack_ms: 15.0,
            release_ms: 280.0,
            sensitivity: 2.4,
            threshold_db: -40.0,
            drive_db: 1.5,
            mix: 0.75,
            output_trim_db: 0.0,
            topology: FilterTopology::StateVariableBandpass,
            direction: SweepDirection::Down,
            detector_mode: EnvelopeDetectorMode::Rms,
            link_mode: ChannelLinkMode::StereoLinked,
            saturation_mode: DriveSaturationMode::Clean,
            bypass: false,
        }
    }

    pub fn vocal_formant(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            min_freq_hz: 450.0,
            max_freq_hz: 2_600.0,
            resonance_q: 5.0,
            attack_ms: 12.0,
            release_ms: 180.0,
            sensitivity: 2.0,
            threshold_db: -38.0,
            drive_db: 0.0,
            mix: 0.65,
            output_trim_db: 0.0,
            topology: FilterTopology::FormantHighpass,
            direction: SweepDirection::Up,
            detector_mode: EnvelopeDetectorMode::Hybrid,
            link_mode: ChannelLinkMode::DualMono,
            saturation_mode: DriveSaturationMode::SoftTape,
            bypass: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoWahTelemetry {
    pub envelope_left: f32,
    pub envelope_right: f32,
    pub cutoff_left_hz: f32,
    pub cutoff_right_hz: f32,
    pub peak_in_linear: f32,
    pub peak_out_linear: f32,
    pub gate_open: bool,
    pub processed_frames: u64,
    pub non_finite_sanitized_count: u64,
    pub telemetry_hash: u64,
}

impl Default for AutoWahTelemetry {
    fn default() -> Self {
        Self {
            envelope_left: 0.0,
            envelope_right: 0.0,
            cutoff_left_hz: 0.0,
            cutoff_right_hz: 0.0,
            peak_in_linear: 0.0,
            peak_out_linear: 0.0,
            gate_open: false,
            processed_frames: 0,
            non_finite_sanitized_count: 0,
            telemetry_hash: FNV_OFFSET_BASIS,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeFollower {
    peak_state: f64,
    rms_sq_state: f64,
}

impl EnvelopeFollower {
    fn new() -> Self {
        Self {
            peak_state: 0.0,
            rms_sq_state: 0.0,
        }
    }

    fn reset(&mut self) {
        self.peak_state = 0.0;
        self.rms_sq_state = 0.0;
    }

    fn update(
        &mut self,
        sample_abs: f64,
        attack_coeff: f64,
        release_coeff: f64,
        mode: EnvelopeDetectorMode,
    ) -> f64 {
        let coeff_peak = if sample_abs > self.peak_state {
            attack_coeff
        } else {
            release_coeff
        };
        self.peak_state =
            flush_subnormal(self.peak_state + coeff_peak * (sample_abs - self.peak_state));

        let sq = sample_abs * sample_abs;
        let coeff_rms = if sq > self.rms_sq_state {
            attack_coeff
        } else {
            release_coeff
        };
        self.rms_sq_state =
            flush_subnormal(self.rms_sq_state + coeff_rms * (sq - self.rms_sq_state));

        match mode {
            EnvelopeDetectorMode::Peak => self.peak_state,
            EnvelopeDetectorMode::Rms => sqrt_f64(self.rms_sq_state),
            EnvelopeDetectorMode::Hybrid => {
                0.55 * self.peak_state + 0.45 * sqrt_f64(self.rms_sq_state)
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct TptSvf {
    ic1eq: f64,
    ic2eq: f64,
}

impl TptSvf {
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
        sample_rate_hz: f64,
        resonance_q: f64,
        topology: FilterTopology,
    ) -> f64 {
        let safe_cutoff = cutoff_hz.clamp(20.0, sample_rate_hz * MAX_NYQUIST_RATIO);
        let g = tan_pos_clamped(PI * safe_cutoff / sample_rate_hz);
        let k = 1.0 / resonance_q.clamp(MIN_Q, MAX_Q);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let v3 = input - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;

        self.ic1eq = flush_subnormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_subnormal(2.0 * v2 - self.ic2eq);

        let raw = match topology {
            FilterTopology::StateVariableBandpass => v1,
            FilterTopology::ResonantLowpass => v2,
            FilterTopology::FormantHighpass => input - k * v1 - v2,
            FilterTopology::NotchWah => input - k * v1,
        };

        if raw.is_finite() {
            flush_subnormal(raw)
        } else {
            self.reset();
            0.0
        }
    }
}

#[derive(Debug, Clone)]
pub struct MixAutoWahDsp {
    config: AutoWahConfig,
    sample_rate_hz: f64,
    attack_coeff: f64,
    release_coeff: f64,
    drive_gain: f64,
    output_trim_gain: f64,
    threshold_db: f64,
    sensitivity: f64,
    min_freq_hz: f64,
    max_freq_hz: f64,
    resonance_q: f64,
    mix: f64,
    env_left: EnvelopeFollower,
    env_right: EnvelopeFollower,
    filter_left: TptSvf,
    filter_right: TptSvf,
    last_env_left: f64,
    last_env_right: f64,
    last_cutoff_left_hz: f64,
    last_cutoff_right_hz: f64,
    peak_in_linear: f64,
    peak_out_linear: f64,
    gate_open: bool,
    processed_frames: u64,
    non_finite_sanitized_count: u64,
}

impl MixAutoWahDsp {
    pub fn new(config: AutoWahConfig) -> Result<Self, AutoWahError> {
        config.validate()?;
        let mut dsp = Self {
            config,
            sample_rate_hz: f64::from(config.sample_rate_hz),
            attack_coeff: 0.0,
            release_coeff: 0.0,
            drive_gain: 1.0,
            output_trim_gain: 1.0,
            threshold_db: f64::from(config.threshold_db),
            sensitivity: f64::from(config.sensitivity),
            min_freq_hz: f64::from(config.min_freq_hz),
            max_freq_hz: f64::from(config.max_freq_hz),
            resonance_q: f64::from(config.resonance_q),
            mix: f64::from(config.mix),
            env_left: EnvelopeFollower::new(),
            env_right: EnvelopeFollower::new(),
            filter_left: TptSvf::new(),
            filter_right: TptSvf::new(),
            last_env_left: 0.0,
            last_env_right: 0.0,
            last_cutoff_left_hz: f64::from(config.min_freq_hz),
            last_cutoff_right_hz: f64::from(config.min_freq_hz),
            peak_in_linear: 0.0,
            peak_out_linear: 0.0,
            gate_open: false,
            processed_frames: 0,
            non_finite_sanitized_count: 0,
        };
        dsp.recompute_coefficients();
        Ok(dsp)
    }

    pub fn set_config(&mut self, config: AutoWahConfig) -> Result<(), AutoWahError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn config(&self) -> &AutoWahConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.env_left.reset();
        self.env_right.reset();
        self.filter_left.reset();
        self.filter_right.reset();
        self.last_env_left = 0.0;
        self.last_env_right = 0.0;
        self.last_cutoff_left_hz = self.base_cutoff_hz();
        self.last_cutoff_right_hz = self.base_cutoff_hz();
        self.peak_in_linear = 0.0;
        self.peak_out_linear = 0.0;
        self.gate_open = false;
        self.processed_frames = 0;
        self.non_finite_sanitized_count = 0;
    }

    pub fn estimated_cutoff_hz(&self, normalized_envelope: f32) -> f32 {
        let env = f64::from(sanitize_f32(normalized_envelope)).clamp(0.0, 1.0);
        self.map_envelope_to_cutoff(env) as f32
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let (out_l, _) = self.process_sample_stereo(input, input);
        out_l
    }

    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (clean_l, bad_l) = sanitize_with_flag(f64::from(left));
        let (clean_r, bad_r) = sanitize_with_flag(f64::from(right));
        if bad_l {
            self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(1);
        }
        if bad_r {
            self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(1);
        }

        let in_peak = clean_l.abs().max(clean_r.abs());
        if in_peak > self.peak_in_linear {
            self.peak_in_linear = in_peak;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.bypass {
            self.gate_open = false;
            if in_peak > self.peak_out_linear {
                self.peak_out_linear = in_peak;
            }
            return (clean_l as f32, clean_r as f32);
        }

        let driven_l = apply_saturation(clean_l * self.drive_gain, self.config.saturation_mode);
        let driven_r = apply_saturation(clean_r * self.drive_gain, self.config.saturation_mode);

        let (norm_env_l, norm_env_r) = match self.config.link_mode {
            ChannelLinkMode::StereoLinked => {
                let linked_abs = 0.7 * driven_l.abs().max(driven_r.abs())
                    + 0.3 * 0.5 * (driven_l.abs() + driven_r.abs());
                let raw = self.env_left.update(
                    linked_abs,
                    self.attack_coeff,
                    self.release_coeff,
                    self.config.detector_mode,
                );
                let _ = self.env_right.update(
                    linked_abs,
                    self.attack_coeff,
                    self.release_coeff,
                    self.config.detector_mode,
                );
                let shaped = shape_envelope(raw, self.threshold_db, self.sensitivity);
                (shaped, shaped)
            }
            ChannelLinkMode::DualMono => {
                let raw_l = self.env_left.update(
                    driven_l.abs(),
                    self.attack_coeff,
                    self.release_coeff,
                    self.config.detector_mode,
                );
                let raw_r = self.env_right.update(
                    driven_r.abs(),
                    self.attack_coeff,
                    self.release_coeff,
                    self.config.detector_mode,
                );
                (
                    shape_envelope(raw_l, self.threshold_db, self.sensitivity),
                    shape_envelope(raw_r, self.threshold_db, self.sensitivity),
                )
            }
        };

        let cutoff_l = self.map_envelope_to_cutoff(norm_env_l);
        let cutoff_r = self.map_envelope_to_cutoff(norm_env_r);

        let wet_l = self.filter_left.process(
            driven_l,
            cutoff_l,
            self.sample_rate_hz,
            self.resonance_q,
            self.config.topology,
        );
        let wet_r = self.filter_right.process(
            driven_r,
            cutoff_r,
            self.sample_rate_hz,
            self.resonance_q,
            self.config.topology,
        );

        let dry_gain = 1.0 - self.mix;
        let out_l =
            flush_subnormal((clean_l * dry_gain + wet_l * self.mix) * self.output_trim_gain);
        let out_r =
            flush_subnormal((clean_r * dry_gain + wet_r * self.mix) * self.output_trim_gain);

        let final_l = if out_l.is_finite() { out_l } else { 0.0 };
        let final_r = if out_r.is_finite() { out_r } else { 0.0 };

        let out_peak = final_l.abs().max(final_r.abs());
        if out_peak > self.peak_out_linear {
            self.peak_out_linear = out_peak;
        }

        self.last_env_left = norm_env_l;
        self.last_env_right = norm_env_r;
        self.last_cutoff_left_hz = cutoff_l;
        self.last_cutoff_right_hz = cutoff_r;
        self.gate_open = norm_env_l > 0.001 || norm_env_r > 0.001;

        (final_l as f32, final_r as f32)
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), AutoWahError> {
        if left.len() != right.len() {
            return Err(AutoWahError::InvalidChannelLayout);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample_stereo(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_stereo_checked(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<AutoWahTelemetry, AutoWahError> {
        if left.len() != right.len() {
            return Err(AutoWahError::InvalidChannelLayout);
        }
        for sample in left.iter().chain(right.iter()) {
            if !sample.is_finite() {
                return Err(AutoWahError::NonFiniteInput);
            }
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample_stereo(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(self.telemetry())
    }

    pub fn telemetry(&self) -> AutoWahTelemetry {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_mix_u32(h, (self.last_env_left as f32).to_bits());
        h = fnv_mix_u32(h, (self.last_env_right as f32).to_bits());
        h = fnv_mix_u32(h, (self.last_cutoff_left_hz as f32).to_bits());
        h = fnv_mix_u32(h, (self.last_cutoff_right_hz as f32).to_bits());
        h = fnv_mix_u32(h, (self.peak_in_linear as f32).to_bits());
        h = fnv_mix_u32(h, (self.peak_out_linear as f32).to_bits());
        h = fnv_mix_u64(h, u64::from(self.gate_open));
        h = fnv_mix_u64(h, self.processed_frames);
        h = fnv_mix_u64(h, self.non_finite_sanitized_count);

        AutoWahTelemetry {
            envelope_left: self.last_env_left as f32,
            envelope_right: self.last_env_right as f32,
            cutoff_left_hz: self.last_cutoff_left_hz as f32,
            cutoff_right_hz: self.last_cutoff_right_hz as f32,
            peak_in_linear: self.peak_in_linear as f32,
            peak_out_linear: self.peak_out_linear as f32,
            gate_open: self.gate_open,
            processed_frames: self.processed_frames,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
            telemetry_hash: h,
        }
    }

    fn recompute_coefficients(&mut self) {
        self.sample_rate_hz = f64::from(self.config.sample_rate_hz);
        self.attack_coeff = time_ms_to_coeff(f64::from(self.config.attack_ms), self.sample_rate_hz);
        self.release_coeff =
            time_ms_to_coeff(f64::from(self.config.release_ms), self.sample_rate_hz);
        self.drive_gain = db_to_linear(f64::from(self.config.drive_db));
        self.output_trim_gain = db_to_linear(f64::from(self.config.output_trim_db));
        self.threshold_db = f64::from(self.config.threshold_db);
        self.sensitivity = f64::from(self.config.sensitivity);
        self.min_freq_hz = f64::from(self.config.min_freq_hz);
        self.max_freq_hz = f64::from(self.config.max_freq_hz);
        self.resonance_q = f64::from(self.config.resonance_q);
        self.mix = f64::from(self.config.mix);
        self.last_cutoff_left_hz = self.map_envelope_to_cutoff(self.last_env_left);
        self.last_cutoff_right_hz = self.map_envelope_to_cutoff(self.last_env_right);
    }

    fn base_cutoff_hz(&self) -> f64 {
        match self.config.direction {
            SweepDirection::Up => self.min_freq_hz,
            SweepDirection::Down => self.max_freq_hz,
        }
    }

    fn map_envelope_to_cutoff(&self, env: f64) -> f64 {
        let clamped_env = env.clamp(0.0, 1.0);
        let sweep = match self.config.direction {
            SweepDirection::Up => clamped_env,
            SweepDirection::Down => 1.0 - clamped_env,
        };
        let ratio = self.max_freq_hz / self.min_freq_hz;
        let cutoff = self.min_freq_hz * exp_f64(sweep * ln_f64(ratio));
        cutoff.clamp(self.min_freq_hz, self.max_freq_hz)
    }
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = (time_ms * 0.001 * sample_rate_hz).max(1.0);
    (1.0 - exp_f64(-1.0 / samples)).clamp(0.0, 1.0)
}

fn shape_envelope(raw_env: f64, threshold_db: f64, sensitivity: f64) -> f64 {
    if raw_env <= SUBNORMAL_THRESHOLD || !raw_env.is_finite() {
        return 0.0;
    }
    let env_db = 20.0 * ln_f64(raw_env) / LN10;
    let half_knee = KNEE_DB * 0.5;
    let diff = env_db - threshold_db;
    let over_db = if diff <= -half_knee {
        0.0
    } else if diff < half_knee {
        let t = diff + half_knee;
        (t * t) / (2.0 * KNEE_DB)
    } else {
        diff
    };
    if over_db <= 0.0 {
        return 0.0;
    }
    let span_db = (0.0 - threshold_db).max(6.0);
    let normalized = (over_db / span_db) * sensitivity;
    normalized.clamp(0.0, 1.0)
}

fn apply_saturation(x: f64, mode: DriveSaturationMode) -> f64 {
    let clean = flush_subnormal(x);
    match mode {
        DriveSaturationMode::Clean => clean.clamp(-8.0, 8.0),
        DriveSaturationMode::SoftTape => tanh_approx(clean * 0.9) / 0.9,
        DriveSaturationMode::WarmTube => {
            let asym = clean + 0.06 * clean * clean;
            tanh_approx(asym.clamp(-6.0, 6.0))
        }
    }
}

fn tanh_approx(x: f64) -> f64 {
    if x >= 8.0 {
        return 1.0;
    }
    if x <= -8.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * LN10 / 20.0)
}

fn flush_subnormal(x: f64) -> f64 {
    if x.abs() < SUBNORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() && f64::from(x).abs() >= SUBNORMAL_THRESHOLD {
        x
    } else {
        0.0
    }
}

fn sanitize_with_flag(x: f64) -> (f64, bool) {
    if x.is_finite() {
        (flush_subnormal(x), false)
    } else {
        (0.0, true)
    }
}

fn floor_to_i64(x: f64) -> i64 {
    let i = x as i64;
    if (i as f64) > x { i - 1 } else { i }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::MAX } else { 0.0 };
    }
    let xc = x.clamp(-700.0, 700.0);
    let k = floor_to_i64(xc / LN2 + 0.5);
    let r = xc - (k as f64) * LN2;
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut n = 1_u32;
    while n <= 12 {
        term *= r / f64::from(n);
        sum += term;
        n += 1;
    }

    let biased = k + 1023;
    if biased <= 0 {
        return 0.0;
    }
    if biased >= 2047 {
        return f64::MAX;
    }
    let scale = f64::from_bits((biased as u64) << 52);
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -700.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp_raw;
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut term = u;
    let mut sum = u;
    let mut n = 1_u32;
    while n < 12 {
        term *= u2;
        sum += term / f64::from(2 * n + 1);
        n += 1;
    }
    (e as f64) * LN2 + 2.0 * sum
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(guess_bits);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

fn tan_pos_clamped(x: f64) -> f64 {
    let xc = x.clamp(1.0e-6, PI * MAX_NYQUIST_RATIO);
    let x2 = xc * xc;
    let s = xc
        * (1.0 - x2 / 6.0 + (x2 * x2) / 120.0 - (x2 * x2 * x2) / 5_040.0
            + (x2 * x2 * x2 * x2) / 362_880.0);
    let c =
        1.0 - x2 / 2.0 + (x2 * x2) / 24.0 - (x2 * x2 * x2) / 720.0 + (x2 * x2 * x2 * x2) / 40_320.0;
    s / c.max(1.0e-6)
}

fn fnv_mix_u32(mut hash: u64, value: u32) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_mix_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
