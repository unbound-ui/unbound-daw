#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, LN_2, LN_10, PI};
use core::fmt;

const MAX_BANDS: usize = 8;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_FREQ_HZ: f32 = 10.0;
const MAX_NYQUIST_RATIO: f32 = 0.48;
const MIN_Q_FACTOR: f32 = 0.1;
const MAX_Q_FACTOR: f32 = 24.0;
const MIN_SIDECHAIN_Q: f32 = 0.2;
const MAX_SIDECHAIN_Q: f32 = 20.0;
const MIN_STATIC_GAIN_DB: f32 = -24.0;
const MAX_STATIC_GAIN_DB: f32 = 24.0;
const MIN_DYNAMIC_RANGE_DB: f32 = -24.0;
const MAX_DYNAMIC_RANGE_DB: f32 = 24.0;
const MIN_THRESHOLD_DB: f32 = -80.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 20.0;
const MIN_KNEE_WIDTH_DB: f32 = 0.0;
const MAX_KNEE_WIDTH_DB: f32 = 24.0;
const MIN_ATTACK_MS: f32 = 0.1;
const MAX_ATTACK_MS: f32 = 500.0;
const MIN_RELEASE_MS: f32 = 5.0;
const MAX_RELEASE_MS: f32 = 5_000.0;
const MIN_SMOOTHING_MS: f32 = 0.0;
const MAX_SMOOTHING_MS: f32 = 200.0;
const MIN_OUTPUT_TRIM_DB: f32 = -24.0;
const MAX_OUTPUT_TRIM_DB: f32 = 24.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const FLOOR_LINEAR: f64 = 1.0e-12;
const FLOOR_DB: f32 = -120.0;
const BIDIRECTIONAL_NOISE_FLOOR_DB: f64 = -75.0;
const RMS_WINDOW_MS: f64 = 10.0;
const TWO_PI: f64 = 2.0 * PI;

pub fn max_bands() -> usize {
    MAX_BANDS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicEqError {
    InvalidSampleRate,
    InvalidBandCount,
    BandIndexOutOfRange,
    InvalidFrequency,
    InvalidQFactor,
    InvalidStaticGain,
    InvalidDynamicRange,
    InvalidThreshold,
    InvalidRatio,
    InvalidKneeWidth,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidSidechainFrequency,
    InvalidSidechainQ,
    InvalidSmoothingMs,
    InvalidStereoLink,
    InvalidOutputTrim,
    InvalidDryWetMix,
    BufferLengthMismatch,
    SidechainLengthMismatch,
}

impl fmt::Display for DynamicEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限数值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidBandCount => "频段数量无效，必须位于 1 至 8 之间",
            Self::BandIndexOutOfRange => "频段索引越界，超出当前已配置频段范围",
            Self::InvalidFrequency => {
                "中心频率无效，必须为有限数值且位于 10 Hz 至奈奎斯特频率 48% 之间"
            }
            Self::InvalidQFactor => "品质因数无效，必须为有限数值且位于 0.1 至 24.0 之间",
            Self::InvalidStaticGain => {
                "静态增益无效，必须为有限数值且位于 -24.0 dB 至 +24.0 dB 之间"
            }
            Self::InvalidDynamicRange => {
                "最大动态范围无效，必须为有限数值且位于 -24.0 dB 至 +24.0 dB 之间"
            }
            Self::InvalidThreshold => "触发阈值无效，必须为有限数值且位于 -80.0 dB 至 0.0 dB 之间",
            Self::InvalidRatio => "压缩或扩展比率无效，必须为有限数值且位于 1.0 至 20.0 之间",
            Self::InvalidKneeWidth => "软拐点宽度无效，必须为有限数值且位于 0.0 dB 至 24.0 dB 之间",
            Self::InvalidAttackMs => "启动时间无效，必须为有限数值且位于 0.1 ms 至 500.0 ms 之间",
            Self::InvalidReleaseMs => "释放时间无效，必须为有限数值且位于 5.0 ms 至 5000.0 ms 之间",
            Self::InvalidSidechainFrequency => {
                "侧链侦测频率无效，必须为有限数值且位于 10 Hz 至奈奎斯特频率 48% 之间"
            }
            Self::InvalidSidechainQ => {
                "侧链带通品质因数无效，必须为有限数值且位于 0.2 至 20.0 之间"
            }
            Self::InvalidSmoothingMs => {
                "系数平滑时间无效，必须为有限数值且位于 0.0 ms 至 200.0 ms 之间"
            }
            Self::InvalidStereoLink => "立体声链接系数无效，必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputTrim => {
                "输出微调增益无效，必须为有限数值且位于 -24.0 dB 至 +24.0 dB 之间"
            }
            Self::InvalidDryWetMix => "干湿比混合系数无效，必须为有限数值且位于 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
            Self::SidechainLengthMismatch => "外部侧链缓冲区长度与主音频缓冲区长度不一致",
        };
        f.write_str(message)
    }
}

impl Error for DynamicEqError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandFilterShape {
    Peak,
    LowShelf,
    HighShelf,
    BandPass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidechainSource {
    Internal,
    External,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicDirection {
    DownwardCompress,
    UpwardBoost,
    Bidirectional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelTopology {
    Stereo,
    MidSide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandRouting {
    Both,
    LeftOrMid,
    RightOrSide,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicBandConfig {
    pub enabled: bool,
    pub shape: BandFilterShape,
    pub frequency_hz: f32,
    pub q_factor: f32,
    pub static_gain_db: f32,
    pub dynamic_direction: DynamicDirection,
    pub max_dynamic_range_db: f32,
    pub threshold_db: f32,
    pub ratio: f32,
    pub knee_width_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub detector_mode: DetectorMode,
    pub sidechain_source: SidechainSource,
    pub sidechain_freq_hz: f32,
    pub sidechain_q: f32,
    pub routing: BandRouting,
    pub coeff_smoothing_ms: f32,
}

impl Default for DynamicBandConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            shape: BandFilterShape::Peak,
            frequency_hz: 1_000.0,
            q_factor: 1.0,
            static_gain_db: 0.0,
            dynamic_direction: DynamicDirection::DownwardCompress,
            max_dynamic_range_db: 12.0,
            threshold_db: -18.0,
            ratio: 4.0,
            knee_width_db: 6.0,
            attack_ms: 10.0,
            release_ms: 120.0,
            detector_mode: DetectorMode::Rms,
            sidechain_source: SidechainSource::Internal,
            sidechain_freq_hz: 1_000.0,
            sidechain_q: 1.4,
            routing: BandRouting::Both,
            coeff_smoothing_ms: 5.0,
        }
    }
}

impl DynamicBandConfig {
    pub fn validate(&self, sample_rate_hz: f32) -> Result<(), DynamicEqError> {
        let max_freq = sample_rate_hz * MAX_NYQUIST_RATIO;
        if !self.frequency_hz.is_finite()
            || self.frequency_hz < MIN_FREQ_HZ
            || self.frequency_hz > max_freq
        {
            return Err(DynamicEqError::InvalidFrequency);
        }
        if !self.q_factor.is_finite()
            || self.q_factor < MIN_Q_FACTOR
            || self.q_factor > MAX_Q_FACTOR
        {
            return Err(DynamicEqError::InvalidQFactor);
        }
        if !self.static_gain_db.is_finite()
            || self.static_gain_db < MIN_STATIC_GAIN_DB
            || self.static_gain_db > MAX_STATIC_GAIN_DB
        {
            return Err(DynamicEqError::InvalidStaticGain);
        }
        if !self.max_dynamic_range_db.is_finite()
            || self.max_dynamic_range_db < MIN_DYNAMIC_RANGE_DB
            || self.max_dynamic_range_db > MAX_DYNAMIC_RANGE_DB
        {
            return Err(DynamicEqError::InvalidDynamicRange);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(DynamicEqError::InvalidThreshold);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(DynamicEqError::InvalidRatio);
        }
        if !self.knee_width_db.is_finite()
            || self.knee_width_db < MIN_KNEE_WIDTH_DB
            || self.knee_width_db > MAX_KNEE_WIDTH_DB
        {
            return Err(DynamicEqError::InvalidKneeWidth);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(DynamicEqError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(DynamicEqError::InvalidReleaseMs);
        }
        if !self.sidechain_freq_hz.is_finite()
            || self.sidechain_freq_hz < MIN_FREQ_HZ
            || self.sidechain_freq_hz > max_freq
        {
            return Err(DynamicEqError::InvalidSidechainFrequency);
        }
        if !self.sidechain_q.is_finite()
            || self.sidechain_q < MIN_SIDECHAIN_Q
            || self.sidechain_q > MAX_SIDECHAIN_Q
        {
            return Err(DynamicEqError::InvalidSidechainQ);
        }
        if !self.coeff_smoothing_ms.is_finite()
            || self.coeff_smoothing_ms < MIN_SMOOTHING_MS
            || self.coeff_smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(DynamicEqError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqConfig {
    pub sample_rate_hz: f32,
    pub topology: ChannelTopology,
    pub stereo_link: f32,
    pub output_trim_db: f32,
    pub dry_wet_mix: f32,
    pub band_count: usize,
    pub bands: [DynamicBandConfig; MAX_BANDS],
}

impl Default for DynamicEqConfig {
    fn default() -> Self {
        let mut bands = [DynamicBandConfig::default(); MAX_BANDS];
        let default_freqs = [
            80.0_f32, 200.0, 500.0, 1_000.0, 2_500.0, 5_000.0, 8_000.0, 12_000.0,
        ];
        let mut idx = 0;
        while idx < MAX_BANDS {
            bands[idx].frequency_hz = default_freqs[idx];
            bands[idx].sidechain_freq_hz = default_freqs[idx];
            if idx == 0 {
                bands[idx].shape = BandFilterShape::LowShelf;
            } else if idx == MAX_BANDS - 1 {
                bands[idx].shape = BandFilterShape::HighShelf;
            }
            idx += 1;
        }
        Self {
            sample_rate_hz: 48_000.0,
            topology: ChannelTopology::Stereo,
            stereo_link: 1.0,
            output_trim_db: 0.0,
            dry_wet_mix: 1.0,
            band_count: 4,
            bands,
        }
    }
}

impl DynamicEqConfig {
    pub fn validate(&self) -> Result<(), DynamicEqError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DynamicEqError::InvalidSampleRate);
        }
        if self.band_count == 0 || self.band_count > MAX_BANDS {
            return Err(DynamicEqError::InvalidBandCount);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(DynamicEqError::InvalidStereoLink);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(DynamicEqError::InvalidOutputTrim);
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(DynamicEqError::InvalidDryWetMix);
        }
        let mut idx = 0;
        while idx < self.band_count {
            self.bands[idx].validate(self.sample_rate_hz)?;
            idx += 1;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandTelemetry {
    pub active: bool,
    pub detector_level_db: [f32; 2],
    pub current_dynamic_gain_db: [f32; 2],
    pub current_total_gain_db: [f32; 2],
    pub max_reduction_db: f32,
    pub max_boost_db: f32,
}

impl Default for BandTelemetry {
    fn default() -> Self {
        Self {
            active: false,
            detector_level_db: [FLOOR_DB, FLOOR_DB],
            current_dynamic_gain_db: [0.0, 0.0],
            current_total_gain_db: [0.0, 0.0],
            max_reduction_db: 0.0,
            max_boost_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqTelemetry {
    pub processed_frames: u64,
    pub sanitized_input_samples: u64,
    pub input_peak_db: [f32; 2],
    pub output_peak_db: [f32; 2],
    pub band_count: usize,
    pub bands: [BandTelemetry; MAX_BANDS],
}

impl Default for DynamicEqTelemetry {
    fn default() -> Self {
        Self {
            processed_frames: 0,
            sanitized_input_samples: 0,
            input_peak_db: [FLOOR_DB, FLOOR_DB],
            output_peak_db: [FLOOR_DB, FLOOR_DB],
            band_count: 0,
            bands: [BandTelemetry::default(); MAX_BANDS],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn design(
        shape: BandFilterShape,
        sample_rate_hz: f64,
        freq_hz: f64,
        q_factor: f64,
        gain_db: f64,
    ) -> Self {
        let clamped_freq = freq_hz.clamp(MIN_FREQ_HZ as f64, sample_rate_hz * 0.49);
        let q = q_factor.max(0.05);
        let omega = TWO_PI * clamped_freq / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);

        match shape {
            BandFilterShape::BandPass => {
                let b0 = alpha;
                let b1 = 0.0;
                let b2 = -alpha;
                let a0 = 1.0 + alpha;
                let a1 = -2.0 * cos_w;
                let a2 = 1.0 - alpha;
                Self::normalize(b0, b1, b2, a0, a1, a2)
            }
            BandFilterShape::Peak => {
                if gain_db.abs() < 1.0e-6 {
                    return Self::identity();
                }
                let amp = pow10_f64(gain_db / 40.0);
                let b0 = 1.0 + alpha * amp;
                let b1 = -2.0 * cos_w;
                let b2 = 1.0 - alpha * amp;
                let a0 = 1.0 + alpha / amp;
                let a1 = -2.0 * cos_w;
                let a2 = 1.0 - alpha / amp;
                Self::normalize(b0, b1, b2, a0, a1, a2)
            }
            BandFilterShape::LowShelf => {
                if gain_db.abs() < 1.0e-6 {
                    return Self::identity();
                }
                let amp = pow10_f64(gain_db / 40.0);
                let sqrt_a = sqrt_f64(amp);
                let two_sqrt_a_alpha = 2.0 * sqrt_a * alpha;
                let ap1 = amp + 1.0;
                let am1 = amp - 1.0;
                let b0 = amp * (ap1 - am1 * cos_w + two_sqrt_a_alpha);
                let b1 = 2.0 * amp * (am1 - ap1 * cos_w);
                let b2 = amp * (ap1 - am1 * cos_w - two_sqrt_a_alpha);
                let a0 = ap1 + am1 * cos_w + two_sqrt_a_alpha;
                let a1 = -2.0 * (am1 + ap1 * cos_w);
                let a2 = ap1 + am1 * cos_w - two_sqrt_a_alpha;
                Self::normalize(b0, b1, b2, a0, a1, a2)
            }
            BandFilterShape::HighShelf => {
                if gain_db.abs() < 1.0e-6 {
                    return Self::identity();
                }
                let amp = pow10_f64(gain_db / 40.0);
                let sqrt_a = sqrt_f64(amp);
                let two_sqrt_a_alpha = 2.0 * sqrt_a * alpha;
                let ap1 = amp + 1.0;
                let am1 = amp - 1.0;
                let b0 = amp * (ap1 + am1 * cos_w + two_sqrt_a_alpha);
                let b1 = -2.0 * amp * (am1 + ap1 * cos_w);
                let b2 = amp * (ap1 + am1 * cos_w - two_sqrt_a_alpha);
                let a0 = ap1 - am1 * cos_w + two_sqrt_a_alpha;
                let a1 = 2.0 * (am1 - ap1 * cos_w);
                let a2 = ap1 - am1 * cos_w - two_sqrt_a_alpha;
                Self::normalize(b0, b1, b2, a0, a1, a2)
            }
        }
    }

    fn normalize(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        if !a0.is_finite() || a0.abs() < 1.0e-18 {
            return Self::identity();
        }
        let inv_a0 = 1.0 / a0;
        let out = Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        };
        if out.is_finite() {
            out
        } else {
            Self::identity()
        }
    }

    fn is_finite(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
    }

    fn smooth_toward(&mut self, target: Self, alpha: f64) {
        if alpha >= 1.0 {
            *self = target;
            return;
        }
        self.b0 += alpha * (target.b0 - self.b0);
        self.b1 += alpha * (target.b1 - self.b1);
        self.b2 += alpha * (target.b2 - self.b2);
        self.a1 += alpha * (target.a1 - self.a1);
        self.a2 += alpha * (target.a2 - self.a2);
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadTdf2 {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl BiquadTdf2 {
    const fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    fn smooth_coeffs(&mut self, target: BiquadCoeffs, alpha: f64) {
        self.coeffs.smooth_toward(target, alpha);
    }

    fn process_sample(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = self.coeffs.b0 * x + self.z1;
        let next_z1 = self.coeffs.b1 * x - self.coeffs.a1 * y + self.z2;
        let next_z2 = self.coeffs.b2 * x - self.coeffs.a2 * y;
        if !y.is_finite() || !next_z1.is_finite() || !next_z2.is_finite() {
            self.reset();
            return 0.0;
        }
        self.z1 = flush_denormal_f64(next_z1);
        self.z2 = flush_denormal_f64(next_z2);
        flush_denormal_f64(y)
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeChannelState {
    rms_sq: f64,
    envelope: f64,
}

impl EnvelopeChannelState {
    const fn new() -> Self {
        Self {
            rms_sq: 0.0,
            envelope: 0.0,
        }
    }

    fn reset(&mut self) {
        self.rms_sq = 0.0;
        self.envelope = 0.0;
    }

    fn update(
        &mut self,
        sample: f64,
        mode: DetectorMode,
        rms_coeff: f64,
        attack_coeff: f64,
        release_coeff: f64,
    ) -> f64 {
        let clean = sanitize_f64(sample);
        let raw_level = match mode {
            DetectorMode::Peak => clean.abs(),
            DetectorMode::Rms => {
                let sq = clean * clean;
                self.rms_sq = flush_denormal_f64(rms_coeff * self.rms_sq + (1.0 - rms_coeff) * sq);
                sqrt_f64(self.rms_sq.max(0.0))
            }
        };
        let coeff = if raw_level > self.envelope {
            attack_coeff
        } else {
            release_coeff
        };
        self.envelope = flush_denormal_f64(coeff * self.envelope + (1.0 - coeff) * raw_level);
        self.envelope
    }
}

#[derive(Debug, Clone, Copy)]
struct BandState {
    config: DynamicBandConfig,
    attack_coeff: f64,
    release_coeff: f64,
    rms_coeff: f64,
    coeff_smooth_alpha: f64,
    sidechain_filter: [BiquadTdf2; 2],
    detector: [EnvelopeChannelState; 2],
    main_filter: [BiquadTdf2; 2],
    telemetry: BandTelemetry,
}

impl BandState {
    fn from_config(config: DynamicBandConfig, sample_rate_hz: f64) -> Self {
        let sc_coeffs = BiquadCoeffs::design(
            BandFilterShape::BandPass,
            sample_rate_hz,
            config.sidechain_freq_hz as f64,
            config.sidechain_q as f64,
            0.0,
        );
        let main_coeffs = BiquadCoeffs::design(
            config.shape,
            sample_rate_hz,
            config.frequency_hz as f64,
            config.q_factor as f64,
            config.static_gain_db as f64,
        );
        Self {
            config,
            attack_coeff: time_ms_to_pole(config.attack_ms as f64, sample_rate_hz),
            release_coeff: time_ms_to_pole(config.release_ms as f64, sample_rate_hz),
            rms_coeff: time_ms_to_pole(RMS_WINDOW_MS, sample_rate_hz),
            coeff_smooth_alpha: smoothing_ms_to_alpha(
                config.coeff_smoothing_ms as f64,
                sample_rate_hz,
            ),
            sidechain_filter: [BiquadTdf2::new(sc_coeffs), BiquadTdf2::new(sc_coeffs)],
            detector: [EnvelopeChannelState::new(), EnvelopeChannelState::new()],
            main_filter: [BiquadTdf2::new(main_coeffs), BiquadTdf2::new(main_coeffs)],
            telemetry: BandTelemetry {
                active: config.enabled,
                ..BandTelemetry::default()
            },
        }
    }

    fn update_config(&mut self, config: DynamicBandConfig, sample_rate_hz: f64) {
        self.config = config;
        self.attack_coeff = time_ms_to_pole(config.attack_ms as f64, sample_rate_hz);
        self.release_coeff = time_ms_to_pole(config.release_ms as f64, sample_rate_hz);
        self.rms_coeff = time_ms_to_pole(RMS_WINDOW_MS, sample_rate_hz);
        self.coeff_smooth_alpha =
            smoothing_ms_to_alpha(config.coeff_smoothing_ms as f64, sample_rate_hz);
        let sc_coeffs = BiquadCoeffs::design(
            BandFilterShape::BandPass,
            sample_rate_hz,
            config.sidechain_freq_hz as f64,
            config.sidechain_q as f64,
            0.0,
        );
        self.sidechain_filter[0].set_coeffs(sc_coeffs);
        self.sidechain_filter[1].set_coeffs(sc_coeffs);
        self.telemetry.active = config.enabled;
    }

    fn reset(&mut self, sample_rate_hz: f64) {
        let main_coeffs = BiquadCoeffs::design(
            self.config.shape,
            sample_rate_hz,
            self.config.frequency_hz as f64,
            self.config.q_factor as f64,
            self.config.static_gain_db as f64,
        );
        let mut ch = 0;
        while ch < 2 {
            self.sidechain_filter[ch].reset();
            self.detector[ch].reset();
            self.main_filter[ch].reset();
            self.main_filter[ch].set_coeffs(main_coeffs);
            ch += 1;
        }
        self.telemetry = BandTelemetry {
            active: self.config.enabled,
            ..BandTelemetry::default()
        };
    }

    fn reset_peak_meters(&mut self) {
        self.telemetry.max_reduction_db = 0.0;
        self.telemetry.max_boost_db = 0.0;
    }

    fn applies_to_channel(&self, channel: usize) -> bool {
        match self.config.routing {
            BandRouting::Both => true,
            BandRouting::LeftOrMid => channel == 0,
            BandRouting::RightOrSide => channel == 1,
        }
    }

    fn process_frame(
        &mut self,
        main_pair: [f64; 2],
        ext_sc_pair: [f64; 2],
        stereo_link: f64,
        sample_rate_hz: f64,
    ) -> [f64; 2] {
        if !self.config.enabled {
            self.telemetry.active = false;
            self.telemetry.current_dynamic_gain_db = [0.0, 0.0];
            self.telemetry.current_total_gain_db = [0.0, 0.0];
            return main_pair;
        }
        self.telemetry.active = true;

        let sc_input = match self.config.sidechain_source {
            SidechainSource::Internal => main_pair,
            SidechainSource::External => ext_sc_pair,
        };

        let sc_filtered_0 = self.sidechain_filter[0].process_sample(sc_input[0]);
        let sc_filtered_1 = self.sidechain_filter[1].process_sample(sc_input[1]);

        let env_0 = self.detector[0].update(
            sc_filtered_0,
            self.config.detector_mode,
            self.rms_coeff,
            self.attack_coeff,
            self.release_coeff,
        );
        let env_1 = self.detector[1].update(
            sc_filtered_1,
            self.config.detector_mode,
            self.rms_coeff,
            self.attack_coeff,
            self.release_coeff,
        );

        let linked_env = if env_0 > env_1 { env_0 } else { env_1 };
        let eff_envs = [
            env_0 * (1.0 - stereo_link) + linked_env * stereo_link,
            env_1 * (1.0 - stereo_link) + linked_env * stereo_link,
        ];

        let mut output = main_pair;
        let mut ch = 0;
        while ch < 2 {
            let env_db = linear_to_db_f64(eff_envs[ch]);
            self.telemetry.detector_level_db[ch] = env_db as f32;

            if !self.applies_to_channel(ch) {
                self.telemetry.current_dynamic_gain_db[ch] = 0.0;
                self.telemetry.current_total_gain_db[ch] = 0.0;
                ch += 1;
                continue;
            }

            let dyn_gain_db = compute_dynamic_gain_db(
                env_db,
                self.config.threshold_db as f64,
                self.config.ratio as f64,
                self.config.knee_width_db as f64,
                self.config.max_dynamic_range_db as f64,
                self.config.dynamic_direction,
            );
            let total_gain_db =
                (self.config.static_gain_db as f64 + dyn_gain_db).clamp(-36.0, 36.0);

            self.telemetry.current_dynamic_gain_db[ch] = dyn_gain_db as f32;
            self.telemetry.current_total_gain_db[ch] = total_gain_db as f32;

            if dyn_gain_db < 0.0 {
                let reduction = (-dyn_gain_db) as f32;
                if reduction > self.telemetry.max_reduction_db {
                    self.telemetry.max_reduction_db = reduction;
                }
            } else if dyn_gain_db > 0.0 {
                let boost = dyn_gain_db as f32;
                if boost > self.telemetry.max_boost_db {
                    self.telemetry.max_boost_db = boost;
                }
            }

            let target_coeffs = BiquadCoeffs::design(
                self.config.shape,
                sample_rate_hz,
                self.config.frequency_hz as f64,
                self.config.q_factor as f64,
                total_gain_db,
            );
            self.main_filter[ch].smooth_coeffs(target_coeffs, self.coeff_smooth_alpha);
            output[ch] = self.main_filter[ch].process_sample(main_pair[ch]);
            ch += 1;
        }
        output
    }
}

pub struct DynamicEqProcessor {
    config: DynamicEqConfig,
    output_trim_linear: f64,
    bands: [BandState; MAX_BANDS],
    processed_frames: u64,
    sanitized_input_samples: u64,
    input_peak_linear: [f64; 2],
    output_peak_linear: [f64; 2],
}

impl DynamicEqProcessor {
    pub fn new(config: DynamicEqConfig) -> Result<Self, DynamicEqError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let default_band = BandState::from_config(DynamicBandConfig::default(), sr);
        let mut bands = [default_band; MAX_BANDS];
        let mut idx = 0;
        while idx < MAX_BANDS {
            bands[idx] = BandState::from_config(config.bands[idx], sr);
            idx += 1;
        }
        Ok(Self {
            output_trim_linear: db_to_linear_f64(config.output_trim_db as f64),
            config,
            bands,
            processed_frames: 0,
            sanitized_input_samples: 0,
            input_peak_linear: [0.0, 0.0],
            output_peak_linear: [0.0, 0.0],
        })
    }

    pub fn config(&self) -> &DynamicEqConfig {
        &self.config
    }

    pub fn update_band_config(
        &mut self,
        band_index: usize,
        band_config: DynamicBandConfig,
    ) -> Result<(), DynamicEqError> {
        if band_index >= self.config.band_count {
            return Err(DynamicEqError::BandIndexOutOfRange);
        }
        band_config.validate(self.config.sample_rate_hz)?;
        self.config.bands[band_index] = band_config;
        self.bands[band_index].update_config(band_config, self.config.sample_rate_hz as f64);
        Ok(())
    }

    pub fn set_band_enabled(
        &mut self,
        band_index: usize,
        enabled: bool,
    ) -> Result<(), DynamicEqError> {
        if band_index >= self.config.band_count {
            return Err(DynamicEqError::BandIndexOutOfRange);
        }
        self.config.bands[band_index].enabled = enabled;
        self.bands[band_index].config.enabled = enabled;
        self.bands[band_index].telemetry.active = enabled;
        Ok(())
    }

    pub fn set_topology(&mut self, topology: ChannelTopology) {
        self.config.topology = topology;
    }

    pub fn set_stereo_link(&mut self, stereo_link: f32) -> Result<(), DynamicEqError> {
        if !stereo_link.is_finite() || !(0.0..=1.0).contains(&stereo_link) {
            return Err(DynamicEqError::InvalidStereoLink);
        }
        self.config.stereo_link = stereo_link;
        Ok(())
    }

    pub fn set_output_trim_db(&mut self, output_trim_db: f32) -> Result<(), DynamicEqError> {
        if !output_trim_db.is_finite()
            || !(MIN_OUTPUT_TRIM_DB..=MAX_OUTPUT_TRIM_DB).contains(&output_trim_db)
        {
            return Err(DynamicEqError::InvalidOutputTrim);
        }
        self.config.output_trim_db = output_trim_db;
        self.output_trim_linear = db_to_linear_f64(output_trim_db as f64);
        Ok(())
    }

    pub fn set_dry_wet_mix(&mut self, dry_wet_mix: f32) -> Result<(), DynamicEqError> {
        if !dry_wet_mix.is_finite() || !(0.0..=1.0).contains(&dry_wet_mix) {
            return Err(DynamicEqError::InvalidDryWetMix);
        }
        self.config.dry_wet_mix = dry_wet_mix;
        Ok(())
    }

    pub fn reset(&mut self) {
        let sr = self.config.sample_rate_hz as f64;
        let mut idx = 0;
        while idx < MAX_BANDS {
            self.bands[idx].reset(sr);
            idx += 1;
        }
        self.processed_frames = 0;
        self.sanitized_input_samples = 0;
        self.input_peak_linear = [0.0, 0.0];
        self.output_peak_linear = [0.0, 0.0];
    }

    pub fn reset_peak_meters(&mut self) {
        self.input_peak_linear = [0.0, 0.0];
        self.output_peak_linear = [0.0, 0.0];
        let mut idx = 0;
        while idx < self.config.band_count {
            self.bands[idx].reset_peak_meters();
            idx += 1;
        }
    }

    pub fn process_frame(
        &mut self,
        left_in: f32,
        right_in: f32,
        ext_sc_left: Option<f32>,
        ext_sc_right: Option<f32>,
    ) -> (f32, f32) {
        let dry_l = self.sanitize_input_sample(left_in);
        let dry_r = self.sanitize_input_sample(right_in);
        let sc_l = match ext_sc_left {
            Some(v) => self.sanitize_input_sample(v),
            None => dry_l,
        };
        let sc_r = match ext_sc_right {
            Some(v) => self.sanitize_input_sample(v),
            None => dry_r,
        };

        let abs_in_l = dry_l.abs();
        let abs_in_r = dry_r.abs();
        if abs_in_l > self.input_peak_linear[0] {
            self.input_peak_linear[0] = abs_in_l;
        }
        if abs_in_r > self.input_peak_linear[1] {
            self.input_peak_linear[1] = abs_in_r;
        }

        let mut work = encode_topology([dry_l, dry_r], self.config.topology);
        let sc_work = encode_topology([sc_l, sc_r], self.config.topology);

        let stereo_link = self.config.stereo_link as f64;
        let sr = self.config.sample_rate_hz as f64;
        let mut idx = 0;
        while idx < self.config.band_count {
            work = self.bands[idx].process_frame(work, sc_work, stereo_link, sr);
            idx += 1;
        }

        let wet_lr = decode_topology(work, self.config.topology);
        let mix = self.config.dry_wet_mix as f64;
        let out_l =
            flush_denormal_f64((dry_l * (1.0 - mix) + wet_lr[0] * mix) * self.output_trim_linear);
        let out_r =
            flush_denormal_f64((dry_r * (1.0 - mix) + wet_lr[1] * mix) * self.output_trim_linear);

        let abs_out_l = out_l.abs();
        let abs_out_r = out_r.abs();
        if abs_out_l > self.output_peak_linear[0] {
            self.output_peak_linear[0] = abs_out_l;
        }
        if abs_out_r > self.output_peak_linear[1] {
            self.output_peak_linear[1] = abs_out_r;
        }

        self.processed_frames = self.processed_frames.saturating_add(1);
        (out_l as f32, out_r as f32)
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), DynamicEqError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(DynamicEqError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < len {
            let (out_l, out_r) = self.process_frame(left_in[idx], right_in[idx], None, None);
            left_out[idx] = out_l;
            right_out[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_stereo_block_with_sidechain(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        sc_left: &[f32],
        sc_right: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), DynamicEqError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(DynamicEqError::BufferLengthMismatch);
        }
        if sc_left.len() != len || sc_right.len() != len {
            return Err(DynamicEqError::SidechainLengthMismatch);
        }
        let mut idx = 0;
        while idx < len {
            let (out_l, out_r) = self.process_frame(
                left_in[idx],
                right_in[idx],
                Some(sc_left[idx]),
                Some(sc_right[idx]),
            );
            left_out[idx] = out_l;
            right_out[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> DynamicEqTelemetry {
        let mut bands = [BandTelemetry::default(); MAX_BANDS];
        let mut idx = 0;
        while idx < self.config.band_count {
            bands[idx] = self.bands[idx].telemetry;
            idx += 1;
        }
        DynamicEqTelemetry {
            processed_frames: self.processed_frames,
            sanitized_input_samples: self.sanitized_input_samples,
            input_peak_db: [
                linear_to_db_f64(self.input_peak_linear[0]) as f32,
                linear_to_db_f64(self.input_peak_linear[1]) as f32,
            ],
            output_peak_db: [
                linear_to_db_f64(self.output_peak_linear[0]) as f32,
                linear_to_db_f64(self.output_peak_linear[1]) as f32,
            ],
            band_count: self.config.band_count,
            bands,
        }
    }

    fn sanitize_input_sample(&mut self, value: f32) -> f64 {
        if !value.is_finite() {
            self.sanitized_input_samples = self.sanitized_input_samples.saturating_add(1);
            0.0
        } else {
            flush_denormal_f64(value as f64)
        }
    }
}

fn encode_topology(lr: [f64; 2], topology: ChannelTopology) -> [f64; 2] {
    match topology {
        ChannelTopology::Stereo => lr,
        ChannelTopology::MidSide => [
            (lr[0] + lr[1]) * FRAC_1_SQRT_2,
            (lr[0] - lr[1]) * FRAC_1_SQRT_2,
        ],
    }
}

fn decode_topology(pair: [f64; 2], topology: ChannelTopology) -> [f64; 2] {
    match topology {
        ChannelTopology::Stereo => pair,
        ChannelTopology::MidSide => [
            (pair[0] + pair[1]) * FRAC_1_SQRT_2,
            (pair[0] - pair[1]) * FRAC_1_SQRT_2,
        ],
    }
}

fn compute_dynamic_gain_db(
    env_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_width_db: f64,
    max_dynamic_range_db: f64,
    direction: DynamicDirection,
) -> f64 {
    let range_limit = max_dynamic_range_db.abs();
    if range_limit < 1.0e-6 || ratio <= 1.0 + 1.0e-6 {
        return 0.0;
    }
    let slope = 1.0 - 1.0 / ratio;
    match direction {
        DynamicDirection::DownwardCompress => {
            let over = soft_knee_overshoot(env_db - threshold_db, knee_width_db);
            let raw = -(over * slope);
            raw.clamp(-range_limit, 0.0)
        }
        DynamicDirection::UpwardBoost => {
            let over = soft_knee_overshoot(env_db - threshold_db, knee_width_db);
            let raw = over * slope;
            raw.clamp(0.0, range_limit)
        }
        DynamicDirection::Bidirectional => {
            let diff = env_db - threshold_db;
            if diff >= 0.0 {
                let over = soft_knee_overshoot(diff, knee_width_db);
                let raw = -(over * slope);
                raw.clamp(-range_limit, 0.0)
            } else if env_db > BIDIRECTIONAL_NOISE_FLOOR_DB {
                let under = soft_knee_overshoot(-diff, knee_width_db);
                let floor_taper = ((env_db - BIDIRECTIONAL_NOISE_FLOOR_DB) / 12.0).clamp(0.0, 1.0);
                let raw = under * slope * floor_taper;
                raw.clamp(0.0, range_limit)
            } else {
                0.0
            }
        }
    }
}

fn soft_knee_overshoot(diff: f64, knee_width_db: f64) -> f64 {
    if knee_width_db <= 1.0e-6 {
        return if diff > 0.0 { diff } else { 0.0 };
    }
    let half_knee = 0.5 * knee_width_db;
    if diff <= -half_knee {
        0.0
    } else if diff >= half_knee {
        diff
    } else {
        let shifted = diff + half_knee;
        (shifted * shifted) / (2.0 * knee_width_db)
    }
}

fn time_ms_to_pole(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let time_sec = (time_ms * 0.001).max(1.0e-6);
    exp_f64(-1.0 / (time_sec * sample_rate_hz))
}

fn smoothing_ms_to_alpha(smoothing_ms: f64, sample_rate_hz: f64) -> f64 {
    if smoothing_ms <= 1.0e-6 {
        1.0
    } else {
        1.0 - time_ms_to_pole(smoothing_ms, sample_rate_hz)
    }
}

fn sanitize_f64(value: f64) -> f64 {
    if value.is_finite() {
        flush_denormal_f64(value)
    } else {
        0.0
    }
}

fn flush_denormal_f64(value: f64) -> f64 {
    if value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub(crate) fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let half_exp = (exp >> 1) + 1023;
    let mut guess = f64::from_bits(((half_exp as u64) << 52) | (bits & 0x000f_ffff_ffff_ffff));
    let mut iter = 0;
    while iter < 7 {
        guess = 0.5 * (guess + x / guess);
        iter += 1;
    }
    guess
}

pub(crate) fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() { f64::MAX } else { 0.0 };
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
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut n = 1;
    while n <= 14 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let biased = (k + 1023).clamp(1, 2046) as u64;
    let pow2 = f64::from_bits(biased << 52);
    sum * pow2
}

pub(crate) fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -708.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mut m = f64::from_bits((1023_u64 << 52) | (bits & 0x000f_ffff_ffff_ffff));
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        exp += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut power = y;
    let mut acc = 0.0;
    let mut k = 1;
    while k <= 19 {
        acc += power / (k as f64);
        power *= y2;
        k += 2;
    }
    2.0 * acc + (exp as f64) * LN_2
}

pub(crate) fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

pub(crate) fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

pub(crate) fn db_to_linear_f64(db: f64) -> f64 {
    pow10_f64(db * 0.05)
}

pub(crate) fn linear_to_db_f64(value: f64) -> f64 {
    if !value.is_finite() || value <= FLOOR_LINEAR {
        FLOOR_DB as f64
    } else {
        20.0 * log10_f64(value)
    }
}

pub(crate) fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let turns = x / TWO_PI;
    let whole = if turns >= 0.0 {
        (turns + 0.5) as i64
    } else {
        (turns - 0.5) as i64
    };
    let mut r = x - (whole as f64) * TWO_PI;
    if r > PI {
        r -= TWO_PI;
    } else if r < -PI {
        r += TWO_PI;
    }

    let mut sign_s = 1.0;
    let mut sign_c = 1.0;
    if r > FRAC_PI_2 {
        r = PI - r;
        sign_c = -1.0;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
        sign_c = -1.0;
    }

    let swap = r.abs() > FRAC_PI_4;
    let u = if swap {
        if r >= 0.0 {
            FRAC_PI_2 - r
        } else {
            sign_s = -1.0;
            FRAC_PI_2 + r
        }
    } else {
        r
    };

    let u2 = u * u;
    let s_poly = u
        * (1.0
            - u2 / 6.0
                * (1.0 - u2 / 20.0 * (1.0 - u2 / 42.0 * (1.0 - u2 / 72.0 * (1.0 - u2 / 110.0)))));
    let c_poly = 1.0
        - u2 / 2.0 * (1.0 - u2 / 12.0 * (1.0 - u2 / 30.0 * (1.0 - u2 / 56.0 * (1.0 - u2 / 90.0))));

    if swap {
        (sign_s * c_poly, sign_c * s_poly)
    } else {
        (sign_s * s_poly, sign_c * c_poly)
    }
}

#[cfg(test)]
mod tests;
