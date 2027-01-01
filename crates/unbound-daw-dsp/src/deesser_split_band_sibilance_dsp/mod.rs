#![cfg_attr(not(test), no_std)]

#[cfg(test)]
mod tests;

use core::f64::consts::{FRAC_1_SQRT_2, LN_2, LN_10, PI, SQRT_2};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CENTER_FREQ_HZ: f64 = 2_000.0;
const MAX_CENTER_FREQ_HZ: f64 = 12_000.0;
const MIN_Q: f64 = 0.5;
const MAX_Q: f64 = 12.0;
const MIN_CROSSOVER_FREQ_HZ: f64 = 1_000.0;
const MAX_CROSSOVER_FREQ_HZ: f64 = 14_000.0;
const MIN_THRESHOLD_DB: f64 = -60.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_RELATIVE_THRESHOLD_DB: f64 = -36.0;
const MAX_RELATIVE_THRESHOLD_DB: f64 = 12.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 20.0;
const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 12.0;
const MIN_MAX_RANGE_DB: f64 = 0.0;
const MAX_MAX_RANGE_DB: f64 = 30.0;
const MIN_ATTACK_MS: f64 = 0.1;
const MAX_ATTACK_MS: f64 = 50.0;
const MIN_RELEASE_MS: f64 = 5.0;
const MAX_RELEASE_MS: f64 = 500.0;
const MIN_NOISE_FLOOR_DB: f64 = -120.0;
const MAX_NOISE_FLOOR_DB: f64 = -24.0;
const SIDECHAIN_SHELF_CUT_DB: f64 = -18.0;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const LINEAR_EPSILON: f64 = 1.0e-12;
const SILENCE_DB: f64 = -120.0;
const ACTIVE_GR_EPSILON_DB: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeEsserMode {
    Wideband,
    SplitBand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidechainFilterType {
    BandPass,
    HighShelf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThresholdMode {
    Absolute,
    Relative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListenMode {
    Processed,
    SidechainSibilance,
    DeltaRemoved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeEsserError {
    InvalidSampleRate,
    InvalidCenterFrequency,
    InvalidQ,
    InvalidCrossoverFrequency,
    InvalidThreshold,
    InvalidRelativeThreshold,
    InvalidRatio,
    InvalidKnee,
    InvalidMaxRange,
    InvalidAttackTime,
    InvalidReleaseTime,
    InvalidStereoLink,
    InvalidNoiseFloor,
    BufferLengthMismatch,
}

impl DeEsserError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有效有限值且位于 8000 至 384000 Hz 之间",
            Self::InvalidCenterFrequency => {
                "齿音检测中心频率必须位于 2000 至 12000 Hz 且低于奈奎斯特上限"
            }
            Self::InvalidQ => "侧链滤波器 Q 值必须为有限值且位于 0.5 至 12.0 之间",
            Self::InvalidCrossoverFrequency => {
                "分频点频率必须位于 1000 至 14000 Hz 且低于奈奎斯特上限"
            }
            Self::InvalidThreshold => "绝对阈值必须为有限值且位于 -60.0 至 0.0 dB 之间",
            Self::InvalidRelativeThreshold => "相对阈值必须为有限值且位于 -36.0 至 12.0 dB 之间",
            Self::InvalidRatio => "压缩比率必须为有限值且位于 1.0 至 20.0 之间",
            Self::InvalidKnee => "软拐点宽度必须为有限值且位于 0.0 至 12.0 dB 之间",
            Self::InvalidMaxRange => "最大衰减深度必须为有限值且位于 0.0 至 30.0 dB 之间",
            Self::InvalidAttackTime => "启动时间必须为有限值且位于 0.1 至 50.0 ms 之间",
            Self::InvalidReleaseTime => "释放时间必须为有限值且位于 5.0 至 500.0 ms 之间",
            Self::InvalidStereoLink => "立体声联动系数必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidNoiseFloor => "底噪门限必须为有限值且位于 -120.0 至 -24.0 dB 之间",
            Self::BufferLengthMismatch => "左声道与右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for DeEsserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeEsserConfig {
    pub sample_rate_hz: f64,
    pub mode: DeEsserMode,
    pub sidechain_filter: SidechainFilterType,
    pub threshold_mode: ThresholdMode,
    pub listen_mode: ListenMode,
    pub center_freq_hz: f64,
    pub q: f64,
    pub crossover_freq_hz: f64,
    pub threshold_db: f64,
    pub relative_threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub max_range_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub stereo_link: f64,
    pub noise_floor_db: f64,
    pub bypass: bool,
}

impl Default for DeEsserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            mode: DeEsserMode::SplitBand,
            sidechain_filter: SidechainFilterType::BandPass,
            threshold_mode: ThresholdMode::Absolute,
            listen_mode: ListenMode::Processed,
            center_freq_hz: 6_500.0,
            q: 2.0,
            crossover_freq_hz: 4_000.0,
            threshold_db: -24.0,
            relative_threshold_db: -10.0,
            ratio: 4.0,
            knee_db: 2.0,
            max_range_db: 12.0,
            attack_ms: 1.0,
            release_ms: 40.0,
            stereo_link: 1.0,
            noise_floor_db: -72.0,
            bypass: false,
        }
    }
}

impl DeEsserConfig {
    pub fn validate(&self) -> Result<(), DeEsserError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DeEsserError::InvalidSampleRate);
        }
        let nyquist_limit = 0.45 * self.sample_rate_hz;
        if !self.center_freq_hz.is_finite()
            || self.center_freq_hz < MIN_CENTER_FREQ_HZ
            || self.center_freq_hz > MAX_CENTER_FREQ_HZ
            || self.center_freq_hz >= nyquist_limit
        {
            return Err(DeEsserError::InvalidCenterFrequency);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(DeEsserError::InvalidQ);
        }
        if !self.crossover_freq_hz.is_finite()
            || self.crossover_freq_hz < MIN_CROSSOVER_FREQ_HZ
            || self.crossover_freq_hz > MAX_CROSSOVER_FREQ_HZ
            || self.crossover_freq_hz >= nyquist_limit
        {
            return Err(DeEsserError::InvalidCrossoverFrequency);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(DeEsserError::InvalidThreshold);
        }
        if !self.relative_threshold_db.is_finite()
            || self.relative_threshold_db < MIN_RELATIVE_THRESHOLD_DB
            || self.relative_threshold_db > MAX_RELATIVE_THRESHOLD_DB
        {
            return Err(DeEsserError::InvalidRelativeThreshold);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(DeEsserError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB {
            return Err(DeEsserError::InvalidKnee);
        }
        if !self.max_range_db.is_finite()
            || self.max_range_db < MIN_MAX_RANGE_DB
            || self.max_range_db > MAX_MAX_RANGE_DB
        {
            return Err(DeEsserError::InvalidMaxRange);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(DeEsserError::InvalidAttackTime);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(DeEsserError::InvalidReleaseTime);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(DeEsserError::InvalidStereoLink);
        }
        if !self.noise_floor_db.is_finite()
            || self.noise_floor_db < MIN_NOISE_FLOOR_DB
            || self.noise_floor_db > MAX_NOISE_FLOOR_DB
        {
            return Err(DeEsserError::InvalidNoiseFloor);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeEsserMeterSnapshot {
    pub sibilance_level_db: f64,
    pub fullband_level_db: f64,
    pub relative_ratio_db: f64,
    pub gain_reduction_db: f64,
    pub active_sibilance: bool,
}

impl Default for DeEsserMeterSnapshot {
    fn default() -> Self {
        Self {
            sibilance_level_db: SILENCE_DB,
            fullband_level_db: SILENCE_DB,
            relative_ratio_db: 0.0,
            gain_reduction_db: 0.0,
            active_sibilance: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn butterworth_lowpass(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let b1 = 1.0 - cos_w;
        let b0 = 0.5 * b1;
        let b2 = b0;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    fn butterworth_highpass(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let one_plus_cos = 1.0 + cos_w;
        let b0 = 0.5 * one_plus_cos;
        let b1 = -one_plus_cos;
        let b2 = b0;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    fn bandpass_constant_peak(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b0 = alpha;
        let b1 = 0.0;
        let b2 = -alpha;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    fn highshelf_sidechain(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let a_amp = pow10_f64(-SIDECHAIN_SHELF_CUT_DB / 40.0);
        let unity_scale = pow10_f64(SIDECHAIN_SHELF_CUT_DB / 20.0);
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a_amp) * alpha;
        let a_plus_1 = a_amp + 1.0;
        let a_minus_1 = a_amp - 1.0;

        let b0 = a_amp * (a_plus_1 + a_minus_1 * cos_w + two_sqrt_a_alpha);
        let b1 = -2.0 * a_amp * (a_minus_1 + a_plus_1 * cos_w);
        let b2 = a_amp * (a_plus_1 + a_minus_1 * cos_w - two_sqrt_a_alpha);
        let a0 = a_plus_1 - a_minus_1 * cos_w + two_sqrt_a_alpha;
        let a1 = 2.0 * (a_minus_1 - a_plus_1 * cos_w);
        let a2 = a_plus_1 - a_minus_1 * cos_w - two_sqrt_a_alpha;

        Self {
            b0: (b0 / a0) * unity_scale,
            b1: (b1 / a0) * unity_scale,
            b2: (b2 / a0) * unity_scale,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, coeffs: &BiquadCoeffs, input: f64) -> f64 {
        let out = coeffs.b0 * input + self.z1;
        let next_z1 = coeffs.b1 * input - coeffs.a1 * out + self.z2;
        let next_z2 = coeffs.b2 * input - coeffs.a2 * out;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        flush_denormal(out)
    }
}

#[derive(Debug, Clone, Copy)]
struct LinkwitzRiley24Channel {
    lp_stage1: BiquadState,
    lp_stage2: BiquadState,
    hp_stage1: BiquadState,
    hp_stage2: BiquadState,
}

impl LinkwitzRiley24Channel {
    fn new() -> Self {
        Self {
            lp_stage1: BiquadState::new(),
            lp_stage2: BiquadState::new(),
            hp_stage1: BiquadState::new(),
            hp_stage2: BiquadState::new(),
        }
    }

    fn reset(&mut self) {
        self.lp_stage1.reset();
        self.lp_stage2.reset();
        self.hp_stage1.reset();
        self.hp_stage2.reset();
    }

    fn split(
        &mut self,
        lp_coeffs: &BiquadCoeffs,
        hp_coeffs: &BiquadCoeffs,
        input: f64,
    ) -> (f64, f64) {
        let lp1 = self.lp_stage1.process(lp_coeffs, input);
        let low = self.lp_stage2.process(lp_coeffs, lp1);
        let hp1 = self.hp_stage1.process(hp_coeffs, input);
        let high = self.hp_stage2.process(hp_coeffs, hp1);
        (low, high)
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeFollower {
    state: f64,
}

impl EnvelopeFollower {
    fn new() -> Self {
        Self { state: 0.0 }
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn update(&mut self, level: f64, attack_coeff: f64, release_coeff: f64) -> f64 {
        let coeff = if level > self.state {
            attack_coeff
        } else {
            release_coeff
        };
        let next = coeff * self.state + (1.0 - coeff) * level;
        self.state = flush_denormal(next);
        self.state
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    sidechain: BiquadState,
    crossover: LinkwitzRiley24Channel,
    sibilance_env: EnvelopeFollower,
    fullband_env: EnvelopeFollower,
    gain_reduction_db: f64,
    meter: DeEsserMeterSnapshot,
}

impl ChannelState {
    fn new() -> Self {
        Self {
            sidechain: BiquadState::new(),
            crossover: LinkwitzRiley24Channel::new(),
            sibilance_env: EnvelopeFollower::new(),
            fullband_env: EnvelopeFollower::new(),
            gain_reduction_db: 0.0,
            meter: DeEsserMeterSnapshot::default(),
        }
    }

    fn reset(&mut self) {
        self.sidechain.reset();
        self.crossover.reset();
        self.sibilance_env.reset();
        self.fullband_env.reset();
        self.gain_reduction_db = 0.0;
        self.meter = DeEsserMeterSnapshot::default();
    }
}

#[derive(Debug, Clone, Copy)]
struct CompiledCoeffs {
    sidechain: BiquadCoeffs,
    lr_lp: BiquadCoeffs,
    lr_hp: BiquadCoeffs,
    attack_coeff: f64,
    release_coeff: f64,
    rms_attack_coeff: f64,
    rms_release_coeff: f64,
}

impl CompiledCoeffs {
    fn from_config(config: &DeEsserConfig) -> Self {
        let sidechain = match config.sidechain_filter {
            SidechainFilterType::BandPass => BiquadCoeffs::bandpass_constant_peak(
                config.sample_rate_hz,
                config.center_freq_hz,
                config.q,
            ),
            SidechainFilterType::HighShelf => BiquadCoeffs::highshelf_sidechain(
                config.sample_rate_hz,
                config.center_freq_hz,
                config.q,
            ),
        };
        let lr_lp =
            BiquadCoeffs::butterworth_lowpass(config.sample_rate_hz, config.crossover_freq_hz);
        let lr_hp =
            BiquadCoeffs::butterworth_highpass(config.sample_rate_hz, config.crossover_freq_hz);
        let attack_coeff = time_constant_coeff(config.attack_ms, config.sample_rate_hz);
        let release_coeff = time_constant_coeff(config.release_ms, config.sample_rate_hz);
        let rms_attack_coeff =
            time_constant_coeff(config.attack_ms.max(0.5), config.sample_rate_hz);
        let rms_release_coeff =
            time_constant_coeff(config.release_ms.max(10.0), config.sample_rate_hz);

        Self {
            sidechain,
            lr_lp,
            lr_hp,
            attack_coeff,
            release_coeff,
            rms_attack_coeff,
            rms_release_coeff,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DeEsserMono {
    config: DeEsserConfig,
    coeffs: CompiledCoeffs,
    channel: ChannelState,
}

impl DeEsserMono {
    pub fn new(config: DeEsserConfig) -> Result<Self, DeEsserError> {
        config.validate()?;
        let coeffs = CompiledCoeffs::from_config(&config);
        Ok(Self {
            config,
            coeffs,
            channel: ChannelState::new(),
        })
    }

    pub fn config(&self) -> DeEsserConfig {
        self.config
    }

    pub fn update_config(&mut self, config: DeEsserConfig) -> Result<(), DeEsserError> {
        config.validate()?;
        let sr_changed = (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1.0e-9;
        self.config = config;
        self.coeffs = CompiledCoeffs::from_config(&config);
        if sr_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.channel.reset();
    }

    pub fn metering(&self) -> DeEsserMeterSnapshot {
        self.channel.meter
    }

    pub fn process_sample(&mut self, sample: f32) -> f32 {
        let x = sanitize_sample(sample);
        let sidechain_sig = self.channel.sidechain.process(&self.coeffs.sidechain, x);
        let (low, high) = self
            .channel
            .crossover
            .split(&self.coeffs.lr_lp, &self.coeffs.lr_hp, x);

        let sib_sq = self.channel.sibilance_env.update(
            sidechain_sig * sidechain_sig,
            self.coeffs.rms_attack_coeff,
            self.coeffs.rms_release_coeff,
        );
        let full_sq = self.channel.fullband_env.update(
            x * x,
            self.coeffs.rms_attack_coeff,
            self.coeffs.rms_release_coeff,
        );

        let sib_db = power_to_db(sib_sq);
        let full_db = power_to_db(full_sq);
        let rel_db = sib_db - full_db;

        let target_gr_db = if self.config.bypass {
            0.0
        } else {
            compute_target_gain_reduction_db(&self.config, sib_db, full_db)
        };

        let gr_db = smooth_gain_reduction(
            self.channel.gain_reduction_db,
            target_gr_db,
            self.coeffs.attack_coeff,
            self.coeffs.release_coeff,
            self.config.max_range_db,
        );
        self.channel.gain_reduction_db = gr_db;

        self.channel.meter = DeEsserMeterSnapshot {
            sibilance_level_db: sib_db,
            fullband_level_db: full_db,
            relative_ratio_db: rel_db,
            gain_reduction_db: gr_db,
            active_sibilance: gr_db >= ACTIVE_GR_EPSILON_DB,
        };

        if self.config.bypass {
            return x as f32;
        }

        let gain_linear = db_to_linear(-gr_db);
        let processed = match self.config.mode {
            DeEsserMode::Wideband => x * gain_linear,
            DeEsserMode::SplitBand => low + high * gain_linear,
        };

        let output = match self.config.listen_mode {
            ListenMode::Processed => processed,
            ListenMode::SidechainSibilance => sidechain_sig,
            ListenMode::DeltaRemoved => match self.config.mode {
                DeEsserMode::Wideband => x - processed,
                DeEsserMode::SplitBand => (low + high) - processed,
            },
        };
        output as f32
    }

    pub fn process_block(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

#[derive(Debug, Clone)]
pub struct DeEsserStereo {
    config: DeEsserConfig,
    coeffs: CompiledCoeffs,
    left: ChannelState,
    right: ChannelState,
}

impl DeEsserStereo {
    pub fn new(config: DeEsserConfig) -> Result<Self, DeEsserError> {
        config.validate()?;
        let coeffs = CompiledCoeffs::from_config(&config);
        Ok(Self {
            config,
            coeffs,
            left: ChannelState::new(),
            right: ChannelState::new(),
        })
    }

    pub fn config(&self) -> DeEsserConfig {
        self.config
    }

    pub fn update_config(&mut self, config: DeEsserConfig) -> Result<(), DeEsserError> {
        config.validate()?;
        let sr_changed = (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1.0e-9;
        self.config = config;
        self.coeffs = CompiledCoeffs::from_config(&config);
        if sr_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn metering_left(&self) -> DeEsserMeterSnapshot {
        self.left.meter
    }

    pub fn metering_right(&self) -> DeEsserMeterSnapshot {
        self.right.meter
    }

    pub fn process_stereo_sample(&mut self, left_sample: f32, right_sample: f32) -> (f32, f32) {
        let xl = sanitize_sample(left_sample);
        let xr = sanitize_sample(right_sample);

        let sc_l = self.left.sidechain.process(&self.coeffs.sidechain, xl);
        let sc_r = self.right.sidechain.process(&self.coeffs.sidechain, xr);

        let (low_l, high_l) = self
            .left
            .crossover
            .split(&self.coeffs.lr_lp, &self.coeffs.lr_hp, xl);
        let (low_r, high_r) =
            self.right
                .crossover
                .split(&self.coeffs.lr_lp, &self.coeffs.lr_hp, xr);

        let sib_sq_l = self.left.sibilance_env.update(
            sc_l * sc_l,
            self.coeffs.rms_attack_coeff,
            self.coeffs.rms_release_coeff,
        );
        let full_sq_l = self.left.fullband_env.update(
            xl * xl,
            self.coeffs.rms_attack_coeff,
            self.coeffs.rms_release_coeff,
        );

        let sib_sq_r = self.right.sibilance_env.update(
            sc_r * sc_r,
            self.coeffs.rms_attack_coeff,
            self.coeffs.rms_release_coeff,
        );
        let full_sq_r = self.right.fullband_env.update(
            xr * xr,
            self.coeffs.rms_attack_coeff,
            self.coeffs.rms_release_coeff,
        );

        let sib_db_l = power_to_db(sib_sq_l);
        let full_db_l = power_to_db(full_sq_l);
        let sib_db_r = power_to_db(sib_sq_r);
        let full_db_r = power_to_db(full_sq_r);

        let (raw_gr_l, raw_gr_r) = if self.config.bypass {
            (0.0, 0.0)
        } else {
            (
                compute_target_gain_reduction_db(&self.config, sib_db_l, full_db_l),
                compute_target_gain_reduction_db(&self.config, sib_db_r, full_db_r),
            )
        };

        let linked_max = raw_gr_l.max(raw_gr_r);
        let link = self.config.stereo_link;
        let target_gr_l = raw_gr_l * (1.0 - link) + linked_max * link;
        let target_gr_r = raw_gr_r * (1.0 - link) + linked_max * link;

        let gr_l = smooth_gain_reduction(
            self.left.gain_reduction_db,
            target_gr_l,
            self.coeffs.attack_coeff,
            self.coeffs.release_coeff,
            self.config.max_range_db,
        );
        let gr_r = smooth_gain_reduction(
            self.right.gain_reduction_db,
            target_gr_r,
            self.coeffs.attack_coeff,
            self.coeffs.release_coeff,
            self.config.max_range_db,
        );
        self.left.gain_reduction_db = gr_l;
        self.right.gain_reduction_db = gr_r;

        self.left.meter = DeEsserMeterSnapshot {
            sibilance_level_db: sib_db_l,
            fullband_level_db: full_db_l,
            relative_ratio_db: sib_db_l - full_db_l,
            gain_reduction_db: gr_l,
            active_sibilance: gr_l >= ACTIVE_GR_EPSILON_DB,
        };
        self.right.meter = DeEsserMeterSnapshot {
            sibilance_level_db: sib_db_r,
            fullband_level_db: full_db_r,
            relative_ratio_db: sib_db_r - full_db_r,
            gain_reduction_db: gr_r,
            active_sibilance: gr_r >= ACTIVE_GR_EPSILON_DB,
        };

        if self.config.bypass {
            return (xl as f32, xr as f32);
        }

        let gain_l = db_to_linear(-gr_l);
        let gain_r = db_to_linear(-gr_r);

        let proc_l = match self.config.mode {
            DeEsserMode::Wideband => xl * gain_l,
            DeEsserMode::SplitBand => low_l + high_l * gain_l,
        };
        let proc_r = match self.config.mode {
            DeEsserMode::Wideband => xr * gain_r,
            DeEsserMode::SplitBand => low_r + high_r * gain_r,
        };

        let out_l = match self.config.listen_mode {
            ListenMode::Processed => proc_l,
            ListenMode::SidechainSibilance => sc_l,
            ListenMode::DeltaRemoved => match self.config.mode {
                DeEsserMode::Wideband => xl - proc_l,
                DeEsserMode::SplitBand => (low_l + high_l) - proc_l,
            },
        };
        let out_r = match self.config.listen_mode {
            ListenMode::Processed => proc_r,
            ListenMode::SidechainSibilance => sc_r,
            ListenMode::DeltaRemoved => match self.config.mode {
                DeEsserMode::Wideband => xr - proc_r,
                DeEsserMode::SplitBand => (low_r + high_r) - proc_r,
            },
        };

        (out_l as f32, out_r as f32)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DeEsserError> {
        if left.len() != right.len() {
            return Err(DeEsserError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }
}

pub struct LinkwitzRiley24Crossover {
    sample_rate_hz: f64,
    crossover_freq_hz: f64,
    lp_coeffs: BiquadCoeffs,
    hp_coeffs: BiquadCoeffs,
    channel: LinkwitzRiley24Channel,
}

impl LinkwitzRiley24Crossover {
    pub fn new(sample_rate_hz: f64, crossover_freq_hz: f64) -> Result<Self, DeEsserError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DeEsserError::InvalidSampleRate);
        }
        let nyquist_limit = 0.45 * sample_rate_hz;
        if !crossover_freq_hz.is_finite()
            || crossover_freq_hz < MIN_CROSSOVER_FREQ_HZ
            || crossover_freq_hz > MAX_CROSSOVER_FREQ_HZ
            || crossover_freq_hz >= nyquist_limit
        {
            return Err(DeEsserError::InvalidCrossoverFrequency);
        }
        let lp_coeffs = BiquadCoeffs::butterworth_lowpass(sample_rate_hz, crossover_freq_hz);
        let hp_coeffs = BiquadCoeffs::butterworth_highpass(sample_rate_hz, crossover_freq_hz);
        Ok(Self {
            sample_rate_hz,
            crossover_freq_hz,
            lp_coeffs,
            hp_coeffs,
            channel: LinkwitzRiley24Channel::new(),
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn crossover_freq_hz(&self) -> f64 {
        self.crossover_freq_hz
    }

    pub fn reset(&mut self) {
        self.channel.reset();
    }

    pub fn split_sample(&mut self, input: f32) -> (f32, f32) {
        let x = sanitize_sample(input);
        let (low, high) = self.channel.split(&self.lp_coeffs, &self.hp_coeffs, x);
        (low as f32, high as f32)
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    pow10_f64(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= LINEAR_EPSILON {
        return SILENCE_DB;
    }
    let db = 20.0 * log10_f64(linear);
    if db < SILENCE_DB { SILENCE_DB } else { db }
}

fn compute_target_gain_reduction_db(config: &DeEsserConfig, sib_db: f64, full_db: f64) -> f64 {
    if sib_db <= config.noise_floor_db {
        return 0.0;
    }

    let overshoot_db = match config.threshold_mode {
        ThresholdMode::Absolute => sib_db - config.threshold_db,
        ThresholdMode::Relative => {
            if full_db <= config.noise_floor_db {
                return 0.0;
            }
            (sib_db - full_db) - config.relative_threshold_db
        }
    };

    let slope = 1.0 - 1.0 / config.ratio;
    if slope <= 0.0 {
        return 0.0;
    }

    let half_knee = 0.5 * config.knee_db;
    let raw_gr = if config.knee_db > 1.0e-6 {
        if overshoot_db <= -half_knee {
            0.0
        } else if overshoot_db < half_knee {
            let delta = overshoot_db + half_knee;
            slope * (delta * delta) / (2.0 * config.knee_db)
        } else {
            slope * overshoot_db
        }
    } else if overshoot_db > 0.0 {
        slope * overshoot_db
    } else {
        0.0
    };

    raw_gr.clamp(0.0, config.max_range_db)
}

fn smooth_gain_reduction(
    current_gr_db: f64,
    target_gr_db: f64,
    attack_coeff: f64,
    release_coeff: f64,
    max_range_db: f64,
) -> f64 {
    let coeff = if target_gr_db > current_gr_db {
        attack_coeff
    } else {
        release_coeff
    };
    let smoothed = coeff * current_gr_db + (1.0 - coeff) * target_gr_db;
    flush_denormal(smoothed).clamp(0.0, max_range_db)
}

fn time_constant_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let tau_samples = (time_ms * 0.001) * sample_rate_hz;
    if tau_samples <= 1.0e-9 {
        return 0.0;
    }
    exp_f64(-1.0 / tau_samples).clamp(0.0, 0.9999999)
}

fn power_to_db(power: f64) -> f64 {
    if !power.is_finite() || power <= LINEAR_EPSILON * LINEAR_EPSILON {
        return SILENCE_DB;
    }
    let db = 10.0 * log10_f64(power);
    if db < SILENCE_DB { SILENCE_DB } else { db }
}

fn sanitize_sample(sample: f32) -> f64 {
    if sample.is_finite() {
        flush_denormal(sample as f64)
    } else {
        0.0
    }
}

fn flush_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let half_bits = (x.to_bits() >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1);
    let mut y = f64::from_bits(half_bits);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let two_pi = 2.0 * PI;
    let k = floor_f64((x + PI) / two_pi);
    let mut r = x - k * two_pi;
    let mut cos_sign = 1.0;
    let half_pi = 0.5 * PI;
    if r > half_pi {
        r = PI - r;
        cos_sign = -1.0;
    } else if r < -half_pi {
        r = -PI - r;
        cos_sign = -1.0;
    }

    let r2 = r * r;
    let mut sin_sum = r;
    let mut sin_term = r;
    let mut n = 1;
    while n <= 9 {
        let d1 = (2 * n) as f64;
        let d2 = (2 * n + 1) as f64;
        sin_term = -sin_term * r2 / (d1 * d2);
        sin_sum += sin_term;
        n += 1;
    }

    let mut cos_sum = 1.0;
    let mut cos_term = 1.0;
    let mut m = 1;
    while m <= 9 {
        let d1 = (2 * m - 1) as f64;
        let d2 = (2 * m) as f64;
        cos_term = -cos_term * r2 / (d1 * d2);
        cos_sum += cos_term;
        m += 1;
    }

    (sin_sum, cos_sign * cos_sum)
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let fi = i as f64;
    if x < fi { fi - 1.0 } else { fi }
}

fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        (x + 0.5) as i64 as f64
    } else {
        (x - 0.5) as i64 as f64
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-700.0, 700.0);
    let k_f = round_f64(clamped / LN_2);
    let k = k_f as i32;
    let r = clamped - k_f * LN_2;

    let mut sum = 1.0;
    let mut term = 1.0;
    let mut i = 1;
    while i <= 14 {
        term *= r / (i as f64);
        sum += term;
        i += 1;
    }

    let exp_bits = ((k + 1023) as u64) << 52;
    let scale = f64::from_bits(exp_bits);
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mut mant = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if mant > SQRT_2 {
        mant *= 0.5;
        exp += 1;
    }
    let t = (mant - 1.0) / (mant + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut k = 1;
    while k <= 8 {
        term *= t2;
        sum += term / ((2 * k + 1) as f64);
        k += 1;
    }
    (exp as f64) * LN_2 + 2.0 * sum
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}
