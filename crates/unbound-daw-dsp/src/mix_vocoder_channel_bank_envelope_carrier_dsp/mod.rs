#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_BANDS: usize = 32;
const MIN_BANDS: usize = 4;
const MAX_STAGES: usize = 3;
const MIN_SAMPLE_RATE: f32 = 8000.0;
const MAX_SAMPLE_RATE: f32 = 192000.0;
const MIN_FREQ_HZ: f32 = 20.0;
const MAX_Q: f32 = 40.0;
const MIN_Q: f32 = 0.25;
const MAX_ENV_MS: f32 = 5000.0;
const MIN_ENV_MS: f32 = 0.05;
const MAX_HOLD_MS: f32 = 1000.0;
const MAX_RMS_WIN_MS: f32 = 250.0;
const MAX_FORMANT_SEMITONES: f32 = 24.0;
const MAX_CARRIER_SHIFT_BANDS: i32 = 16;
const MAX_TILT_DB_PER_OCT: f32 = 12.0;
const MAX_GAIN_DB: f32 = 36.0;
const MIN_GAIN_DB: f32 = -96.0;
const MAX_DRIVE_DB: f32 = 24.0;
const MAX_DETUNE_CENTS: f32 = 100.0;
const MAX_BAND_TRIM_DB: f32 = 24.0;
const MIN_BAND_TRIM_DB: f32 = -60.0;
const MAX_BLOCK_SIZE: usize = 4096;

const PI: f32 = 3.141592653589793;
const TWO_PI: f32 = 6.283185307179586;
const HALF_PI: f32 = 1.5707963267948966;
const LN_2: f32 = 0.6931471805599453;
const LN_10: f32 = 2.302585092994046;
const INV_LN_2: f32 = 1.4426950408889634;
const INV_LN_10: f32 = 0.4342944819032518;
const SQRT_2: f32 = 1.4142135623730951;
const INV_SQRT_2: f32 = 0.7071067811865475;
const DENORMAL_GUARD: f32 = 1.0e-24;
const EPS: f32 = 1.0e-12;
const ENV_FLOOR: f32 = 1.0e-9;

pub fn max_bands() -> usize {
    MAX_BANDS
}

pub fn min_bands() -> usize {
    MIN_BANDS
}

#[inline]
pub fn is_finite_f32(x: f32) -> bool {
    (x.to_bits() & 0x7f80_0000) != 0x7f80_0000
}

#[inline]
pub fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

#[inline]
pub fn copysign_f32(mag: f32, sign: f32) -> f32 {
    f32::from_bits((mag.to_bits() & 0x7fff_ffff) | (sign.to_bits() & 0x8000_0000))
}

#[inline]
pub fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline]
pub fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

#[inline]
pub fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
pub fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_GUARD || !is_finite_f32(x) {
        0.0
    } else {
        x
    }
}

#[inline]
pub fn floor_f32(x: f32) -> f32 {
    if !is_finite_f32(x) {
        return x;
    }
    if x >= 2_147_483_648.0 || x <= -2_147_483_648.0 {
        return x;
    }
    let i = x as i32;
    let f = i as f32;
    if f > x { f - 1.0 } else { f }
}

#[inline]
pub fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 || !is_finite_f32(x) {
        return 0.0;
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

#[inline]
pub fn ln_f32(x: f32) -> f32 {
    if x <= 0.0 || !is_finite_f32(x) {
        return -87.3;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 23) & 0xff) as i32 - 127;
    let mant = (bits & 0x007f_ffff) | 0x3f80_0000;
    let mut m = f32::from_bits(mant);
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let poly = t
        * (2.0
            + t2 * (0.6666667
                + t2 * (0.4 + t2 * (0.2857143 + t2 * (0.22222222 + t2 * 0.18181819)))));
    (exp as f32) * LN_2 + poly
}

#[inline]
pub fn log10_f32(x: f32) -> f32 {
    ln_f32(x) * INV_LN_10
}

#[inline]
pub fn log2_f32(x: f32) -> f32 {
    ln_f32(x) * INV_LN_2
}

#[inline]
pub fn exp_f32(x: f32) -> f32 {
    if !is_finite_f32(x) {
        return if x > 0.0 { 1.0e30 } else { 0.0 };
    }
    let clamped = clamp_f32(x, -87.0, 87.0);
    let kf = floor_f32(clamped * INV_LN_2 + 0.5);
    let k = kf as i32;
    let r = clamped - kf * LN_2;
    let r2 = r * r;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (0.16666667 + r * (0.041666668 + r * (0.008333334 + r * 0.0013888889)))));
    let pow2_k = f32::from_bits(((k + 127).clamp(1, 254) as u32) << 23);
    let _ = r2;
    poly * pow2_k
}

#[inline]
pub fn pow_f32(base: f32, exponent: f32) -> f32 {
    if base <= 0.0 {
        return if exponent == 0.0 { 1.0 } else { 0.0 };
    }
    exp_f32(exponent * ln_f32(base))
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    if db <= -120.0 {
        0.0
    } else {
        exp_f32(db * LN_10 * 0.05)
    }
}

#[inline]
pub fn linear_to_db(lin: f32) -> f32 {
    let mag = max_f32(abs_f32(lin), 1.0e-6);
    20.0 * log10_f32(mag)
}

#[inline]
pub fn wrap_angle_pi(x: f32) -> f32 {
    if !is_finite_f32(x) {
        return 0.0;
    }
    let turns = floor_f32((x + PI) / TWO_PI);
    x - turns * TWO_PI
}

#[inline]
pub fn sin_f32(x: f32) -> f32 {
    let mut a = wrap_angle_pi(x);
    if a > HALF_PI {
        a = PI - a;
    } else if a < -HALF_PI {
        a = -PI - a;
    }
    let a2 = a * a;
    a * (1.0 + a2 * (-0.16666667 + a2 * (0.008333334 + a2 * (-0.0001984127 + a2 * 2.7557319e-6))))
}

#[inline]
pub fn cos_f32(x: f32) -> f32 {
    let mut a = wrap_angle_pi(x);
    let mut sign = 1.0;
    if a > HALF_PI {
        a = PI - a;
        sign = -1.0;
    } else if a < -HALF_PI {
        a = -PI - a;
        sign = -1.0;
    }
    let a2 = a * a;
    sign * (1.0 + a2 * (-0.5 + a2 * (0.041666668 + a2 * (-0.0013888889 + a2 * 2.4801587e-5))))
}

#[inline]
pub fn tan_f32(x: f32) -> f32 {
    let c = cos_f32(x);
    let denom = if abs_f32(c) < 1.0e-5 {
        copysign_f32(1.0e-5, c)
    } else {
        c
    };
    sin_f32(x) / denom
}

#[inline]
pub fn tanh_f32(x: f32) -> f32 {
    let c = clamp_f32(x, -9.0, 9.0);
    let e2 = exp_f32(2.0 * c);
    (e2 - 1.0) / (e2 + 1.0)
}

#[inline]
pub fn wrap_phase_01(phase: f32) -> f32 {
    let p = phase - floor_f32(phase);
    if p < 0.0 { p + 1.0 } else { p }
}

#[inline]
pub fn hz_to_mel(hz: f32) -> f32 {
    2595.0 * log10_f32(1.0 + max_f32(hz, 0.0) / 700.0)
}

#[inline]
pub fn mel_to_hz(mel: f32) -> f32 {
    700.0 * (pow_f32(10.0, max_f32(mel, 0.0) / 2595.0) - 1.0)
}

#[inline]
pub fn hz_to_erb(hz: f32) -> f32 {
    21.4 * log10_f32(1.0 + 0.00437 * max_f32(hz, 0.0))
}

#[inline]
pub fn erb_to_hz(erb: f32) -> f32 {
    (pow_f32(10.0, max_f32(erb, 0.0) / 21.4) - 1.0) / 0.00437
}

#[inline]
pub fn hz_to_bark(hz: f32) -> f32 {
    let f = max_f32(hz, 0.0);
    let denom = f + 1960.0;
    let b = (26.81 * f) / denom - 0.53;
    max_f32(b, 0.0)
}

#[inline]
pub fn bark_to_hz(bark: f32) -> f32 {
    let b = clamp_f32(bark, 0.0, 26.0) + 0.53;
    (1960.0 * b) / max_f32(26.81 - b, 0.05)
}

#[inline]
pub fn semitones_to_ratio(semitones: f32) -> f32 {
    exp_f32(semitones * (LN_2 / 12.0))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VocoderError {
    InvalidSampleRate,
    InvalidBandCount,
    InvalidFrequencyRange,
    InvalidBandwidthQ,
    InvalidEnvelopeTime,
    InvalidGainOrMix,
    InvalidBlockSize,
    InvalidBandIndex,
    InvalidFormantShift,
    InvalidCarrierParameter,
    InvalidSibilanceConfig,
    InvalidStereoWidth,
    InvalidCarrierShift,
    InvalidBufferLength,
    NonFiniteInput,
}

impl VocoderError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "VOCODER_ERR_SAMPLE_RATE",
            Self::InvalidBandCount => "VOCODER_ERR_BAND_COUNT",
            Self::InvalidFrequencyRange => "VOCODER_ERR_FREQ_RANGE",
            Self::InvalidBandwidthQ => "VOCODER_ERR_BANDWIDTH_Q",
            Self::InvalidEnvelopeTime => "VOCODER_ERR_ENVELOPE_TIME",
            Self::InvalidGainOrMix => "VOCODER_ERR_GAIN_MIX",
            Self::InvalidBlockSize => "VOCODER_ERR_BLOCK_SIZE",
            Self::InvalidBandIndex => "VOCODER_ERR_BAND_INDEX",
            Self::InvalidFormantShift => "VOCODER_ERR_FORMANT_SHIFT",
            Self::InvalidCarrierParameter => "VOCODER_ERR_CARRIER_PARAM",
            Self::InvalidSibilanceConfig => "VOCODER_ERR_SIBILANCE_CFG",
            Self::InvalidStereoWidth => "VOCODER_ERR_STEREO_WIDTH",
            Self::InvalidCarrierShift => "VOCODER_ERR_CARRIER_SHIFT",
            Self::InvalidBufferLength => "VOCODER_ERR_BUFFER_LEN",
            Self::NonFiniteInput => "VOCODER_ERR_NON_FINITE",
        }
    }

    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 192000 Hz 之间。",
            Self::InvalidBandCount => "频段数量无效，必须在 4 到 32 之间。",
            Self::InvalidFrequencyRange => {
                "频段频率范围无效，低频必须不低于 20 Hz 且低于高频与奈奎斯特频率。"
            }
            Self::InvalidBandwidthQ => "滤波器品质因数 Q 无效，必须在 0.25 到 40.0 之间。",
            Self::InvalidEnvelopeTime => "包络时间参数无效，起音、释放或保持时间超出允许范围。",
            Self::InvalidGainOrMix => "增益、驱动或干湿比参数无效，超出安全范围。",
            Self::InvalidBlockSize => "处理块大小无效，必须为非零且不超过 4096 采样点。",
            Self::InvalidBandIndex => "频段索引越界，超出当前配置的频段数量。",
            Self::InvalidFormantShift => "共振峰偏移无效，必须在 -24 到 +24 半音之间。",
            Self::InvalidCarrierParameter => "载波参数无效，基频、失谐、脉宽或噪声比例超出范围。",
            Self::InvalidSibilanceConfig => "齿音处理配置无效，截止频率、阈值或灵敏度超出范围。",
            Self::InvalidStereoWidth => "立体声宽度无效，必须在 0.0 到 2.0 之间。",
            Self::InvalidCarrierShift => "载波频段平移超出允许范围，必须在 -16 到 +16 之间。",
            Self::InvalidBufferLength => "输入输出缓冲区长度不一致，无法执行块处理。",
            Self::NonFiniteInput => "检测到非有限浮点数输入（NaN 或无穷大）。",
        }
    }
}

impl fmt::Display for VocoderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandSpacing {
    Logarithmic,
    Mel,
    Erb,
    Bark,
    Linear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterTopology {
    BiquadBandpass2nd,
    CascadedBandpass4th,
    CascadedBandpass6th,
    ButterworthBandpass,
}

impl FilterTopology {
    pub fn stage_count(&self) -> usize {
        match self {
            Self::BiquadBandpass2nd => 1,
            Self::CascadedBandpass4th | Self::ButterworthBandpass => 2,
            Self::CascadedBandpass6th => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvelopeDetectorMode {
    Peak,
    Rms,
    HybridPeakRms,
    HilbertQuad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarrierSourceMode {
    External,
    InternalSawStack,
    InternalPulse,
    InternalNoise,
    HybridSawNoise,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SibilanceMode {
    Bypass,
    HighPassBlend,
    UnvoicedSwitch,
    AdaptiveTransient,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoFieldMode {
    Mono,
    MidSideSpread,
    AlternatingPan,
    ProgressivePan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModulationMode {
    Multiply,
    CrossSynthWeighted,
    CompressorSidechain,
    RingHybrid,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VocoderConfig {
    pub sample_rate: f32,
    pub band_count: usize,
    pub low_freq_hz: f32,
    pub high_freq_hz: f32,
    pub spacing: BandSpacing,
    pub topology: FilterTopology,
    pub analysis_q: f32,
    pub synthesis_q: f32,
    pub filter_tilt_db_per_oct: f32,
    pub envelope_mode: EnvelopeDetectorMode,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub hold_ms: f32,
    pub rms_window_ms: f32,
    pub env_smoothing_ratio: f32,
    pub formant_shift_semitones: f32,
    pub formant_warp: f32,
    pub carrier_shift_bands: i32,
    pub carrier_mode: CarrierSourceMode,
    pub carrier_freq_hz: f32,
    pub carrier_detune_cents: f32,
    pub carrier_pulse_width: f32,
    pub carrier_noise_mix: f32,
    pub sibilance_mode: SibilanceMode,
    pub sibilance_cutoff_hz: f32,
    pub sibilance_threshold: f32,
    pub sibilance_gain_db: f32,
    pub sibilance_sensitivity: f32,
    pub stereo_mode: StereoFieldMode,
    pub stereo_width: f32,
    pub modulation_mode: ModulationMode,
    pub mod_depth: f32,
    pub gate_threshold_db: f32,
    pub gate_ratio: f32,
    pub output_drive_db: f32,
    pub dry_wet_mix: f32,
    pub output_gain_db: f32,
    pub auto_gain_compensation: bool,
    pub freeze_enabled: bool,
}

impl Default for VocoderConfig {
    fn default() -> Self {
        Self::preset_classic_16_robot()
    }
}

impl VocoderConfig {
    pub fn preset_classic_16_robot() -> Self {
        Self {
            sample_rate: 48000.0,
            band_count: 16,
            low_freq_hz: 100.0,
            high_freq_hz: 8000.0,
            spacing: BandSpacing::Logarithmic,
            topology: FilterTopology::CascadedBandpass4th,
            analysis_q: 4.5,
            synthesis_q: 4.5,
            filter_tilt_db_per_oct: 1.5,
            envelope_mode: EnvelopeDetectorMode::HybridPeakRms,
            attack_ms: 4.0,
            release_ms: 45.0,
            hold_ms: 2.0,
            rms_window_ms: 12.0,
            env_smoothing_ratio: 0.35,
            formant_shift_semitones: 0.0,
            formant_warp: 0.0,
            carrier_shift_bands: 0,
            carrier_mode: CarrierSourceMode::InternalSawStack,
            carrier_freq_hz: 110.0,
            carrier_detune_cents: 8.0,
            carrier_pulse_width: 0.5,
            carrier_noise_mix: 0.08,
            sibilance_mode: SibilanceMode::HighPassBlend,
            sibilance_cutoff_hz: 4500.0,
            sibilance_threshold: 0.18,
            sibilance_gain_db: -6.0,
            sibilance_sensitivity: 1.2,
            stereo_mode: StereoFieldMode::AlternatingPan,
            stereo_width: 0.85,
            modulation_mode: ModulationMode::Multiply,
            mod_depth: 1.0,
            gate_threshold_db: -60.0,
            gate_ratio: 2.5,
            output_drive_db: 1.5,
            dry_wet_mix: 1.0,
            output_gain_db: 0.0,
            auto_gain_compensation: true,
            freeze_enabled: false,
        }
    }

    pub fn preset_warm_analog_12() -> Self {
        Self {
            sample_rate: 48000.0,
            band_count: 12,
            low_freq_hz: 90.0,
            high_freq_hz: 6200.0,
            spacing: BandSpacing::Bark,
            topology: FilterTopology::BiquadBandpass2nd,
            analysis_q: 3.2,
            synthesis_q: 3.5,
            filter_tilt_db_per_oct: -1.0,
            envelope_mode: EnvelopeDetectorMode::Rms,
            attack_ms: 8.0,
            release_ms: 85.0,
            hold_ms: 5.0,
            rms_window_ms: 20.0,
            env_smoothing_ratio: 0.5,
            formant_shift_semitones: -1.5,
            formant_warp: 0.1,
            carrier_shift_bands: 0,
            carrier_mode: CarrierSourceMode::InternalSawStack,
            carrier_freq_hz: 98.0,
            carrier_detune_cents: 14.0,
            carrier_pulse_width: 0.45,
            carrier_noise_mix: 0.04,
            sibilance_mode: SibilanceMode::Bypass,
            sibilance_cutoff_hz: 4000.0,
            sibilance_threshold: 0.25,
            sibilance_gain_db: -12.0,
            sibilance_sensitivity: 1.0,
            stereo_mode: StereoFieldMode::MidSideSpread,
            stereo_width: 0.7,
            modulation_mode: ModulationMode::Multiply,
            mod_depth: 0.95,
            gate_threshold_db: -58.0,
            gate_ratio: 2.0,
            output_drive_db: 3.0,
            dry_wet_mix: 1.0,
            output_gain_db: -1.0,
            auto_gain_compensation: true,
            freeze_enabled: false,
        }
    }

    pub fn preset_intelligibility_24() -> Self {
        Self {
            sample_rate: 48000.0,
            band_count: 24,
            low_freq_hz: 80.0,
            high_freq_hz: 12000.0,
            spacing: BandSpacing::Erb,
            topology: FilterTopology::CascadedBandpass6th,
            analysis_q: 7.5,
            synthesis_q: 7.0,
            filter_tilt_db_per_oct: 2.5,
            envelope_mode: EnvelopeDetectorMode::HilbertQuad,
            attack_ms: 2.0,
            release_ms: 28.0,
            hold_ms: 0.5,
            rms_window_ms: 8.0,
            env_smoothing_ratio: 0.2,
            formant_shift_semitones: 0.0,
            formant_warp: 0.0,
            carrier_shift_bands: 0,
            carrier_mode: CarrierSourceMode::HybridSawNoise,
            carrier_freq_hz: 130.81,
            carrier_detune_cents: 5.0,
            carrier_pulse_width: 0.5,
            carrier_noise_mix: 0.16,
            sibilance_mode: SibilanceMode::AdaptiveTransient,
            sibilance_cutoff_hz: 5200.0,
            sibilance_threshold: 0.14,
            sibilance_gain_db: -3.0,
            sibilance_sensitivity: 1.6,
            stereo_mode: StereoFieldMode::ProgressivePan,
            stereo_width: 0.6,
            modulation_mode: ModulationMode::CrossSynthWeighted,
            mod_depth: 1.0,
            gate_threshold_db: -64.0,
            gate_ratio: 3.0,
            output_drive_db: 0.5,
            dry_wet_mix: 1.0,
            output_gain_db: 0.5,
            auto_gain_compensation: true,
            freeze_enabled: false,
        }
    }

    pub fn preset_whisper_noise_16() -> Self {
        Self {
            sample_rate: 48000.0,
            band_count: 16,
            low_freq_hz: 150.0,
            high_freq_hz: 10000.0,
            spacing: BandSpacing::Mel,
            topology: FilterTopology::ButterworthBandpass,
            analysis_q: 5.0,
            synthesis_q: 5.0,
            filter_tilt_db_per_oct: 3.0,
            envelope_mode: EnvelopeDetectorMode::Peak,
            attack_ms: 1.5,
            release_ms: 22.0,
            hold_ms: 0.0,
            rms_window_ms: 6.0,
            env_smoothing_ratio: 0.15,
            formant_shift_semitones: 2.0,
            formant_warp: 0.0,
            carrier_shift_bands: 0,
            carrier_mode: CarrierSourceMode::InternalNoise,
            carrier_freq_hz: 220.0,
            carrier_detune_cents: 0.0,
            carrier_pulse_width: 0.5,
            carrier_noise_mix: 1.0,
            sibilance_mode: SibilanceMode::UnvoicedSwitch,
            sibilance_cutoff_hz: 3800.0,
            sibilance_threshold: 0.1,
            sibilance_gain_db: 0.0,
            sibilance_sensitivity: 1.8,
            stereo_mode: StereoFieldMode::AlternatingPan,
            stereo_width: 1.2,
            modulation_mode: ModulationMode::Multiply,
            mod_depth: 1.0,
            gate_threshold_db: -55.0,
            gate_ratio: 3.5,
            output_drive_db: 2.0,
            dry_wet_mix: 1.0,
            output_gain_db: 1.0,
            auto_gain_compensation: true,
            freeze_enabled: false,
        }
    }

    pub fn preset_wide_chorus_20() -> Self {
        Self {
            sample_rate: 48000.0,
            band_count: 20,
            low_freq_hz: 85.0,
            high_freq_hz: 9500.0,
            spacing: BandSpacing::Logarithmic,
            topology: FilterTopology::CascadedBandpass4th,
            analysis_q: 5.5,
            synthesis_q: 4.8,
            filter_tilt_db_per_oct: 1.0,
            envelope_mode: EnvelopeDetectorMode::HybridPeakRms,
            attack_ms: 6.0,
            release_ms: 65.0,
            hold_ms: 4.0,
            rms_window_ms: 15.0,
            env_smoothing_ratio: 0.4,
            formant_shift_semitones: 0.5,
            formant_warp: -0.1,
            carrier_shift_bands: 1,
            carrier_mode: CarrierSourceMode::InternalSawStack,
            carrier_freq_hz: 146.83,
            carrier_detune_cents: 22.0,
            carrier_pulse_width: 0.38,
            carrier_noise_mix: 0.06,
            sibilance_mode: SibilanceMode::HighPassBlend,
            sibilance_cutoff_hz: 4800.0,
            sibilance_threshold: 0.2,
            sibilance_gain_db: -4.5,
            sibilance_sensitivity: 1.1,
            stereo_mode: StereoFieldMode::ProgressivePan,
            stereo_width: 1.5,
            modulation_mode: ModulationMode::RingHybrid,
            mod_depth: 0.88,
            gate_threshold_db: -62.0,
            gate_ratio: 2.2,
            output_drive_db: 1.0,
            dry_wet_mix: 0.92,
            output_gain_db: 0.0,
            auto_gain_compensation: true,
            freeze_enabled: false,
        }
    }

    pub fn validate(&self) -> Result<(), VocoderError> {
        if !is_finite_f32(self.sample_rate)
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(VocoderError::InvalidSampleRate);
        }
        if self.band_count < MIN_BANDS || self.band_count > MAX_BANDS {
            return Err(VocoderError::InvalidBandCount);
        }
        let nyquist = self.sample_rate * 0.48;
        if !is_finite_f32(self.low_freq_hz)
            || !is_finite_f32(self.high_freq_hz)
            || self.low_freq_hz < MIN_FREQ_HZ
            || self.high_freq_hz <= self.low_freq_hz
            || self.high_freq_hz > nyquist
        {
            return Err(VocoderError::InvalidFrequencyRange);
        }
        if !is_finite_f32(self.analysis_q)
            || !is_finite_f32(self.synthesis_q)
            || self.analysis_q < MIN_Q
            || self.analysis_q > MAX_Q
            || self.synthesis_q < MIN_Q
            || self.synthesis_q > MAX_Q
        {
            return Err(VocoderError::InvalidBandwidthQ);
        }
        if !is_finite_f32(self.filter_tilt_db_per_oct)
            || abs_f32(self.filter_tilt_db_per_oct) > MAX_TILT_DB_PER_OCT
        {
            return Err(VocoderError::InvalidGainOrMix);
        }
        if !is_finite_f32(self.attack_ms)
            || !is_finite_f32(self.release_ms)
            || !is_finite_f32(self.hold_ms)
            || !is_finite_f32(self.rms_window_ms)
            || !is_finite_f32(self.env_smoothing_ratio)
            || self.attack_ms < MIN_ENV_MS
            || self.attack_ms > MAX_ENV_MS
            || self.release_ms < MIN_ENV_MS
            || self.release_ms > MAX_ENV_MS
            || self.hold_ms < 0.0
            || self.hold_ms > MAX_HOLD_MS
            || self.rms_window_ms < MIN_ENV_MS
            || self.rms_window_ms > MAX_RMS_WIN_MS
            || self.env_smoothing_ratio < 0.0
            || self.env_smoothing_ratio > 1.0
        {
            return Err(VocoderError::InvalidEnvelopeTime);
        }
        if !is_finite_f32(self.formant_shift_semitones)
            || abs_f32(self.formant_shift_semitones) > MAX_FORMANT_SEMITONES
            || !is_finite_f32(self.formant_warp)
            || abs_f32(self.formant_warp) > 1.0
        {
            return Err(VocoderError::InvalidFormantShift);
        }
        if self.carrier_shift_bands < -MAX_CARRIER_SHIFT_BANDS
            || self.carrier_shift_bands > MAX_CARRIER_SHIFT_BANDS
        {
            return Err(VocoderError::InvalidCarrierShift);
        }
        if !is_finite_f32(self.carrier_freq_hz)
            || self.carrier_freq_hz < MIN_FREQ_HZ
            || self.carrier_freq_hz > nyquist * 0.5
            || !is_finite_f32(self.carrier_detune_cents)
            || self.carrier_detune_cents < 0.0
            || self.carrier_detune_cents > MAX_DETUNE_CENTS
            || !is_finite_f32(self.carrier_pulse_width)
            || self.carrier_pulse_width < 0.05
            || self.carrier_pulse_width > 0.95
            || !is_finite_f32(self.carrier_noise_mix)
            || self.carrier_noise_mix < 0.0
            || self.carrier_noise_mix > 1.0
        {
            return Err(VocoderError::InvalidCarrierParameter);
        }
        if !is_finite_f32(self.sibilance_cutoff_hz)
            || self.sibilance_cutoff_hz < 200.0
            || self.sibilance_cutoff_hz > nyquist
            || !is_finite_f32(self.sibilance_threshold)
            || self.sibilance_threshold < 0.0
            || self.sibilance_threshold > 1.0
            || !is_finite_f32(self.sibilance_gain_db)
            || self.sibilance_gain_db < MIN_GAIN_DB
            || self.sibilance_gain_db > MAX_GAIN_DB
            || !is_finite_f32(self.sibilance_sensitivity)
            || self.sibilance_sensitivity < 0.0
            || self.sibilance_sensitivity > 4.0
        {
            return Err(VocoderError::InvalidSibilanceConfig);
        }
        if !is_finite_f32(self.stereo_width) || self.stereo_width < 0.0 || self.stereo_width > 2.0 {
            return Err(VocoderError::InvalidStereoWidth);
        }
        if !is_finite_f32(self.mod_depth)
            || self.mod_depth < 0.0
            || self.mod_depth > 2.0
            || !is_finite_f32(self.gate_threshold_db)
            || self.gate_threshold_db < MIN_GAIN_DB
            || self.gate_threshold_db > 0.0
            || !is_finite_f32(self.gate_ratio)
            || self.gate_ratio < 1.0
            || self.gate_ratio > 20.0
            || !is_finite_f32(self.output_drive_db)
            || self.output_drive_db < 0.0
            || self.output_drive_db > MAX_DRIVE_DB
            || !is_finite_f32(self.dry_wet_mix)
            || self.dry_wet_mix < 0.0
            || self.dry_wet_mix > 1.0
            || !is_finite_f32(self.output_gain_db)
            || self.output_gain_db < MIN_GAIN_DB
            || self.output_gain_db > MAX_GAIN_DB
        {
            return Err(VocoderError::InvalidGainOrMix);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

impl Default for BiquadCoeffs {
    fn default() -> Self {
        Self::identity()
    }
}

impl BiquadCoeffs {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn bandpass_skirt(sample_rate: f32, freq_hz: f32, q: f32) -> Self {
        let f = clamp_f32(freq_hz, MIN_FREQ_HZ, sample_rate * 0.48);
        let q_safe = max_f32(q, MIN_Q);
        let omega = TWO_PI * f / sample_rate;
        let sn = sin_f32(omega);
        let cs = cos_f32(omega);
        let alpha = sn / (2.0 * q_safe);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: alpha * inv_a0,
            b1: 0.0,
            b2: -alpha * inv_a0,
            a1: (-2.0 * cs) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn highpass(sample_rate: f32, freq_hz: f32, q: f32) -> Self {
        let f = clamp_f32(freq_hz, MIN_FREQ_HZ, sample_rate * 0.48);
        let q_safe = max_f32(q, 0.3);
        let omega = TWO_PI * f / sample_rate;
        let sn = sin_f32(omega);
        let cs = cos_f32(omega);
        let alpha = sn / (2.0 * q_safe);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let half = (1.0 + cs) * 0.5;
        Self {
            b0: half * inv_a0,
            b1: -(1.0 + cs) * inv_a0,
            b2: half * inv_a0,
            a1: (-2.0 * cs) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn lowpass(sample_rate: f32, freq_hz: f32, q: f32) -> Self {
        let f = clamp_f32(freq_hz, MIN_FREQ_HZ, sample_rate * 0.48);
        let q_safe = max_f32(q, 0.3);
        let omega = TWO_PI * f / sample_rate;
        let sn = sin_f32(omega);
        let cs = cos_f32(omega);
        let alpha = sn / (2.0 * q_safe);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let half = (1.0 - cs) * 0.5;
        Self {
            b0: half * inv_a0,
            b1: (1.0 - cs) * inv_a0,
            b2: half * inv_a0,
            a1: (-2.0 * cs) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn magnitude_at(&self, sample_rate: f32, freq_hz: f32) -> f32 {
        let f = clamp_f32(freq_hz, 1.0, sample_rate * 0.499);
        let w = TWO_PI * f / sample_rate;
        let cos1 = cos_f32(w);
        let sin1 = sin_f32(w);
        let cos2 = cos_f32(2.0 * w);
        let sin2 = sin_f32(2.0 * w);

        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -(self.b1 * sin1 + self.b2 * sin2);
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -(self.a1 * sin1 + self.a2 * sin2);

        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = max_f32(den_re * den_re + den_im * den_im, EPS);
        sqrt_f32(num_sq / den_sq)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BiquadState {
    z1: f32,
    z2: f32,
}

impl BiquadState {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, coeffs: &BiquadCoeffs, input: f32) -> f32 {
        let out = coeffs.b0 * input + self.z1;
        let z1_next = coeffs.b1 * input - coeffs.a1 * out + self.z2;
        let z2_next = coeffs.b2 * input - coeffs.a2 * out;
        self.z1 = flush_denormal(z1_next);
        self.z2 = flush_denormal(z2_next);
        flush_denormal(out)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HilbertPairApprox {
    ap_a: [f32; 2],
    ap_b: [f32; 2],
}

impl Default for HilbertPairApprox {
    fn default() -> Self {
        Self::new()
    }
}

impl HilbertPairApprox {
    pub fn new() -> Self {
        Self {
            ap_a: [0.0; 2],
            ap_b: [0.0; 2],
        }
    }

    pub fn reset(&mut self) {
        self.ap_a = [0.0; 2];
        self.ap_b = [0.0; 2];
    }

    #[inline]
    pub fn process_envelope(&mut self, x: f32) -> f32 {
        let ca0 = 0.6923878;
        let ca1 = 0.9360654;
        let cb0 = 0.4021921;
        let cb1 = 0.8561711;

        let y0 = ca0 * (x - self.ap_a[0]) + self.ap_a[0];
        let _ = y0;
        let t1 = x - ca0 * self.ap_a[0];
        let out_a1 = ca0 * t1 + self.ap_a[0];
        self.ap_a[0] = flush_denormal(t1);

        let t2 = out_a1 - ca1 * self.ap_a[1];
        let out_a2 = ca1 * t2 + self.ap_a[1];
        self.ap_a[1] = flush_denormal(t2);

        let u1 = x - cb0 * self.ap_b[0];
        let out_b1 = cb0 * u1 + self.ap_b[0];
        self.ap_b[0] = flush_denormal(u1);

        let u2 = out_b1 - cb1 * self.ap_b[1];
        let out_b2 = cb1 * u2 + self.ap_b[1];
        self.ap_b[1] = flush_denormal(u2);

        sqrt_f32(out_a2 * out_a2 + out_b2 * out_b2)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EnvelopeFollower {
    pub value: f32,
    peak_state: f32,
    rms_state_sq: f32,
    prev_value: f32,
    transient_score: f32,
    hold_counter: u32,
    hold_samples: u32,
    attack_coeff: f32,
    release_coeff: f32,
    rms_coeff: f32,
    smooth_coeff: f32,
    mode: EnvelopeDetectorMode,
    hilbert: HilbertPairApprox,
}

impl Default for EnvelopeFollower {
    fn default() -> Self {
        Self::new(
            48000.0,
            4.0,
            45.0,
            2.0,
            12.0,
            0.35,
            EnvelopeDetectorMode::HybridPeakRms,
        )
    }
}

impl EnvelopeFollower {
    pub fn new(
        sample_rate: f32,
        attack_ms: f32,
        release_ms: f32,
        hold_ms: f32,
        rms_window_ms: f32,
        smoothing_ratio: f32,
        mode: EnvelopeDetectorMode,
    ) -> Self {
        let mut env = Self {
            value: 0.0,
            peak_state: 0.0,
            rms_state_sq: 0.0,
            prev_value: 0.0,
            transient_score: 0.0,
            hold_counter: 0,
            hold_samples: 0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            rms_coeff: 0.0,
            smooth_coeff: 0.0,
            mode,
            hilbert: HilbertPairApprox::new(),
        };
        env.configure(
            sample_rate,
            attack_ms,
            release_ms,
            hold_ms,
            rms_window_ms,
            smoothing_ratio,
            mode,
        );
        env
    }

    pub fn configure(
        &mut self,
        sample_rate: f32,
        attack_ms: f32,
        release_ms: f32,
        hold_ms: f32,
        rms_window_ms: f32,
        smoothing_ratio: f32,
        mode: EnvelopeDetectorMode,
    ) {
        let sr = max_f32(sample_rate, MIN_SAMPLE_RATE);
        let atk_s = max_f32(attack_ms, MIN_ENV_MS) * 0.001;
        let rel_s = max_f32(release_ms, MIN_ENV_MS) * 0.001;
        let rms_s = max_f32(rms_window_ms, MIN_ENV_MS) * 0.001;
        self.attack_coeff = exp_f32(-1.0 / (atk_s * sr));
        self.release_coeff = exp_f32(-1.0 / (rel_s * sr));
        self.rms_coeff = exp_f32(-1.0 / (rms_s * sr));
        self.hold_samples = ((max_f32(hold_ms, 0.0) * 0.001) * sr) as u32;
        self.smooth_coeff = clamp_f32(smoothing_ratio, 0.0, 0.98);
        self.mode = mode;
    }

    pub fn reset(&mut self) {
        self.value = 0.0;
        self.peak_state = 0.0;
        self.rms_state_sq = 0.0;
        self.prev_value = 0.0;
        self.transient_score = 0.0;
        self.hold_counter = 0;
        self.hilbert.reset();
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let abs_in = abs_f32(flush_denormal(input));
        let sq = abs_in * abs_in;
        self.rms_state_sq =
            flush_denormal(self.rms_coeff * self.rms_state_sq + (1.0 - self.rms_coeff) * sq);
        let rms_val = sqrt_f32(self.rms_state_sq);

        if abs_in >= self.peak_state {
            self.peak_state =
                self.attack_coeff * self.peak_state + (1.0 - self.attack_coeff) * abs_in;
            self.hold_counter = self.hold_samples;
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
        } else {
            self.peak_state =
                self.release_coeff * self.peak_state + (1.0 - self.release_coeff) * abs_in;
        }
        self.peak_state = flush_denormal(self.peak_state);

        let raw = match self.mode {
            EnvelopeDetectorMode::Peak => self.peak_state,
            EnvelopeDetectorMode::Rms => rms_val * SQRT_2,
            EnvelopeDetectorMode::HybridPeakRms => {
                0.55 * self.peak_state + 0.45 * (rms_val * SQRT_2)
            }
            EnvelopeDetectorMode::HilbertQuad => {
                let hilb = self.hilbert.process_envelope(input);
                let coeff = if hilb > self.value {
                    self.attack_coeff
                } else {
                    self.release_coeff
                };
                coeff * self.value + (1.0 - coeff) * hilb
            }
        };

        let smoothed = self.smooth_coeff * self.value + (1.0 - self.smooth_coeff) * raw;
        let next_val = flush_denormal(max_f32(smoothed, 0.0));
        let delta = next_val - self.prev_value;
        self.prev_value = next_val;
        if delta > 0.0 {
            self.transient_score = clamp_f32(self.transient_score * 0.92 + delta * 6.0, 0.0, 1.0);
        } else {
            self.transient_score *= 0.97;
        }
        self.value = next_val;
        self.value
    }

    #[inline]
    pub fn transient(&self) -> f32 {
        self.transient_score
    }
}

#[derive(Clone, Copy, Debug)]
pub struct XorShift32 {
    state: u32,
}

impl XorShift32 {
    pub fn new(seed: u32) -> Self {
        let s = if seed == 0 { 0x9e37_79b9 } else { seed };
        Self { state: s }
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    #[inline]
    pub fn next_bipolar(&mut self) -> f32 {
        let u = (self.next_u32() >> 8) as f32;
        (u / 8_388_607.5) - 1.0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CarrierOscillatorBank {
    phases: [f32; 3],
    pink_b: [f32; 3],
    rng: XorShift32,
    sample_rate: f32,
    base_freq_hz: f32,
    detune_cents: f32,
    pulse_width: f32,
    noise_mix: f32,
    mode: CarrierSourceMode,
}

impl Default for CarrierOscillatorBank {
    fn default() -> Self {
        Self::new(48000.0)
    }
}

impl CarrierOscillatorBank {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            phases: [0.0, 0.33, 0.67],
            pink_b: [0.0; 3],
            rng: XorShift32::new(0x2370_cafe),
            sample_rate: max_f32(sample_rate, MIN_SAMPLE_RATE),
            base_freq_hz: 110.0,
            detune_cents: 8.0,
            pulse_width: 0.5,
            noise_mix: 0.08,
            mode: CarrierSourceMode::InternalSawStack,
        }
    }

    pub fn configure(&mut self, cfg: &VocoderConfig) {
        self.sample_rate = cfg.sample_rate;
        self.base_freq_hz = cfg.carrier_freq_hz;
        self.detune_cents = cfg.carrier_detune_cents;
        self.pulse_width = cfg.carrier_pulse_width;
        self.noise_mix = cfg.carrier_noise_mix;
        self.mode = cfg.carrier_mode;
    }

    pub fn reset(&mut self) {
        self.phases = [0.0, 0.33, 0.67];
        self.pink_b = [0.0; 3];
        self.rng = XorShift32::new(0x2370_cafe);
    }

    #[inline]
    fn poly_blep(t: f32, dt: f32) -> f32 {
        if dt <= EPS {
            return 0.0;
        }
        if t < dt {
            let x = t / dt;
            x + x - x * x - 1.0
        } else if t > 1.0 - dt {
            let x = (t - 1.0) / dt;
            x * x + x + x + 1.0
        } else {
            0.0
        }
    }

    #[inline]
    fn next_pink_noise(&mut self) -> f32 {
        let white = self.rng.next_bipolar();
        self.pink_b[0] = flush_denormal(0.99765 * self.pink_b[0] + white * 0.099046);
        self.pink_b[1] = flush_denormal(0.96300 * self.pink_b[1] + white * 0.2965164);
        self.pink_b[2] = flush_denormal(0.57000 * self.pink_b[2] + white * 1.0526913);
        let pink = (self.pink_b[0] + self.pink_b[1] + self.pink_b[2] + white * 0.1848) * 0.22;
        clamp_f32(pink, -1.0, 1.0)
    }

    #[inline]
    pub fn next_sample(&mut self, external_input: f32) -> f32 {
        match self.mode {
            CarrierSourceMode::External => flush_denormal(external_input),
            CarrierSourceMode::InternalNoise => self.next_pink_noise(),
            CarrierSourceMode::InternalPulse => {
                let dt = clamp_f32(self.base_freq_hz / self.sample_rate, 0.0001, 0.45);
                let p = self.phases[0];
                let raw = if p < self.pulse_width { 1.0 } else { -1.0 };
                let corr = Self::poly_blep(p, dt)
                    - Self::poly_blep(wrap_phase_01(p - self.pulse_width), dt);
                self.phases[0] = wrap_phase_01(p + dt);
                let tone = (raw + corr) * 0.55;
                let noise = self.next_pink_noise();
                tone * (1.0 - self.noise_mix) + noise * self.noise_mix
            }
            CarrierSourceMode::InternalSawStack | CarrierSourceMode::HybridSawNoise => {
                let det = self.detune_cents * 0.01;
                let ratios = [semitones_to_ratio(-det), 1.0, semitones_to_ratio(det)];
                let mut sum = 0.0;
                for idx in 0..3 {
                    let dt = clamp_f32(
                        (self.base_freq_hz * ratios[idx]) / self.sample_rate,
                        0.0001,
                        0.45,
                    );
                    let p = self.phases[idx];
                    let saw = 2.0 * p - 1.0 - Self::poly_blep(p, dt);
                    self.phases[idx] = wrap_phase_01(p + dt);
                    sum += saw;
                }
                let stack = sum * 0.25;
                let noise = self.next_pink_noise();
                let mix = if self.mode == CarrierSourceMode::HybridSawNoise {
                    max_f32(self.noise_mix, 0.12)
                } else {
                    self.noise_mix
                };
                stack * (1.0 - mix) + noise * mix
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SibilanceProcessor {
    hp_coeffs: BiquadCoeffs,
    hp_state: BiquadState,
    env: EnvelopeFollower,
    prev_sample: f32,
    zcr_smooth: f32,
    last_level: f32,
    mode: SibilanceMode,
    threshold: f32,
    gain_linear: f32,
    sensitivity: f32,
}

impl Default for SibilanceProcessor {
    fn default() -> Self {
        Self::new(48000.0)
    }
}

impl SibilanceProcessor {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            hp_coeffs: BiquadCoeffs::highpass(sample_rate, 4500.0, INV_SQRT_2),
            hp_state: BiquadState::default(),
            env: EnvelopeFollower::new(
                sample_rate,
                1.0,
                25.0,
                0.5,
                5.0,
                0.2,
                EnvelopeDetectorMode::Peak,
            ),
            prev_sample: 0.0,
            zcr_smooth: 0.0,
            last_level: 0.0,
            mode: SibilanceMode::HighPassBlend,
            threshold: 0.18,
            gain_linear: 0.5,
            sensitivity: 1.2,
        }
    }

    pub fn configure(&mut self, cfg: &VocoderConfig) {
        self.hp_coeffs =
            BiquadCoeffs::highpass(cfg.sample_rate, cfg.sibilance_cutoff_hz, INV_SQRT_2);
        self.env.configure(
            cfg.sample_rate,
            1.0,
            25.0,
            0.5,
            5.0,
            0.2,
            EnvelopeDetectorMode::Peak,
        );
        self.mode = cfg.sibilance_mode;
        self.threshold = cfg.sibilance_threshold;
        self.gain_linear = db_to_linear(cfg.sibilance_gain_db);
        self.sensitivity = cfg.sibilance_sensitivity;
    }

    pub fn reset(&mut self) {
        self.hp_state.reset();
        self.env.reset();
        self.prev_sample = 0.0;
        self.zcr_smooth = 0.0;
        self.last_level = 0.0;
    }

    #[inline]
    pub fn process(&mut self, modulator: f32) -> f32 {
        let zero_cross = if (modulator >= 0.0) != (self.prev_sample >= 0.0) {
            1.0
        } else {
            0.0
        };
        self.prev_sample = modulator;
        self.zcr_smooth = 0.992 * self.zcr_smooth + 0.008 * zero_cross;

        let hp = self.hp_state.process(&self.hp_coeffs, modulator);
        let hp_env = self.env.process(hp);
        let out = match self.mode {
            SibilanceMode::Bypass => {
                self.last_level = 0.0;
                0.0
            }
            SibilanceMode::HighPassBlend => {
                self.last_level = clamp_f32(hp_env * self.sensitivity, 0.0, 1.0);
                hp * self.gain_linear
            }
            SibilanceMode::UnvoicedSwitch => {
                let zcr_gate = clamp_f32(
                    (self.zcr_smooth - self.threshold) * 4.0 * self.sensitivity,
                    0.0,
                    1.0,
                );
                self.last_level = zcr_gate;
                hp * self.gain_linear * zcr_gate
            }
            SibilanceMode::AdaptiveTransient => {
                let tr = clamp_f32(self.env.transient() * self.sensitivity, 0.0, 1.0);
                let zcr = clamp_f32((self.zcr_smooth - self.threshold * 0.6) * 3.0, 0.0, 1.0);
                let weight = clamp_f32(max_f32(tr, zcr), 0.0, 1.0);
                self.last_level = weight;
                hp * self.gain_linear * weight
            }
        };
        flush_denormal(out)
    }

    #[inline]
    pub fn level(&self) -> f32 {
        self.last_level
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BandChannel {
    pub center_hz: f32,
    pub target_center_hz: f32,
    pub low_edge_hz: f32,
    pub high_edge_hz: f32,
    pub tilt_gain: f32,
    pub trim_gain: f32,
    pub pan_left: f32,
    pub pan_right: f32,
    pub muted: bool,
    pub soloed: bool,
    pub custom_pan: Option<f32>,
    analysis_coeffs: [BiquadCoeffs; MAX_STAGES],
    synthesis_coeffs: [BiquadCoeffs; MAX_STAGES],
    analysis_state: [BiquadState; MAX_STAGES],
    synthesis_state: [BiquadState; MAX_STAGES],
    stage_count: usize,
    envelope: EnvelopeFollower,
    carrier_envelope: EnvelopeFollower,
    frozen_env: f32,
    last_gain: f32,
    last_clipped: bool,
}

impl Default for BandChannel {
    fn default() -> Self {
        Self {
            center_hz: 440.0,
            target_center_hz: 440.0,
            low_edge_hz: 380.0,
            high_edge_hz: 500.0,
            tilt_gain: 1.0,
            trim_gain: 1.0,
            pan_left: INV_SQRT_2,
            pan_right: INV_SQRT_2,
            muted: false,
            soloed: false,
            custom_pan: None,
            analysis_coeffs: [BiquadCoeffs::identity(); MAX_STAGES],
            synthesis_coeffs: [BiquadCoeffs::identity(); MAX_STAGES],
            analysis_state: [BiquadState::default(); MAX_STAGES],
            synthesis_state: [BiquadState::default(); MAX_STAGES],
            stage_count: 2,
            envelope: EnvelopeFollower::default(),
            carrier_envelope: EnvelopeFollower::default(),
            frozen_env: 0.0,
            last_gain: 0.0,
            last_clipped: false,
        }
    }
}

impl BandChannel {
    pub fn reset(&mut self) {
        for s in 0..MAX_STAGES {
            self.analysis_state[s].reset();
            self.synthesis_state[s].reset();
        }
        self.envelope.reset();
        self.carrier_envelope.reset();
        self.last_gain = 0.0;
        self.last_clipped = false;
    }

    pub fn configure_filters(
        &mut self,
        sample_rate: f32,
        analysis_freq: f32,
        synthesis_freq: f32,
        analysis_q: f32,
        synthesis_q: f32,
        topology: FilterTopology,
    ) {
        self.center_hz = clamp_f32(analysis_freq, MIN_FREQ_HZ, sample_rate * 0.48);
        self.target_center_hz = clamp_f32(synthesis_freq, MIN_FREQ_HZ, sample_rate * 0.48);
        self.stage_count = topology.stage_count();

        let q_scale = match topology {
            FilterTopology::BiquadBandpass2nd => 1.0,
            FilterTopology::CascadedBandpass4th => 0.82,
            FilterTopology::CascadedBandpass6th => 0.72,
            FilterTopology::ButterworthBandpass => INV_SQRT_2,
        };

        for s in 0..MAX_STAGES {
            if s < self.stage_count {
                let offset =
                    if topology == FilterTopology::ButterworthBandpass && self.stage_count == 2 {
                        if s == 0 { 0.94 } else { 1.06 }
                    } else {
                        1.0
                    };
                self.analysis_coeffs[s] = BiquadCoeffs::bandpass_skirt(
                    sample_rate,
                    self.center_hz * offset,
                    max_f32(analysis_q * q_scale, MIN_Q),
                );
                self.synthesis_coeffs[s] = BiquadCoeffs::bandpass_skirt(
                    sample_rate,
                    self.target_center_hz * offset,
                    max_f32(synthesis_q * q_scale, MIN_Q),
                );
            } else {
                self.analysis_coeffs[s] = BiquadCoeffs::identity();
                self.synthesis_coeffs[s] = BiquadCoeffs::identity();
            }
        }
    }

    #[inline]
    pub fn analyze_sample(&mut self, modulator: f32) -> f32 {
        let mut x = modulator;
        for s in 0..self.stage_count {
            x = self.analysis_state[s].process(&self.analysis_coeffs[s], x);
        }
        self.envelope.process(x)
    }

    #[inline]
    pub fn synthesize_sample(&mut self, carrier: f32) -> f32 {
        let mut x = carrier;
        for s in 0..self.stage_count {
            x = self.synthesis_state[s].process(&self.synthesis_coeffs[s], x);
        }
        let _ = self.carrier_envelope.process(x);
        x
    }

    pub fn magnitude_db(&self, sample_rate: f32, freq_hz: f32, synthesis: bool) -> f32 {
        let coeffs = if synthesis {
            &self.synthesis_coeffs
        } else {
            &self.analysis_coeffs
        };
        let mut mag = 1.0;
        for s in 0..self.stage_count {
            mag *= coeffs[s].magnitude_at(sample_rate, freq_hz);
        }
        linear_to_db(mag)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandSnapshot {
    pub center_hz: f32,
    pub target_center_hz: f32,
    pub modulator_env: f32,
    pub carrier_env: f32,
    pub gain_applied: f32,
    pub pan_left: f32,
    pub pan_right: f32,
    pub is_active: bool,
    pub is_clipped: bool,
}

impl Default for BandSnapshot {
    fn default() -> Self {
        Self {
            center_hz: 0.0,
            target_center_hz: 0.0,
            modulator_env: 0.0,
            carrier_env: 0.0,
            gain_applied: 0.0,
            pan_left: 0.0,
            pan_right: 0.0,
            is_active: false,
            is_clipped: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FrameTelemetry {
    pub modulator_rms_db: f32,
    pub carrier_rms_db: f32,
    pub output_rms_db: f32,
    pub output_peak_db: f32,
    pub spectral_centroid_hz: f32,
    pub spectral_flatness: f32,
    pub unvoiced_ratio: f32,
    pub active_band_count: usize,
    pub auto_gain_db: f32,
    pub freeze_active: bool,
    pub sibilance_level: f32,
    pub clipped_samples: u64,
    pub total_frames_processed: u64,
    pub band_snapshots: [BandSnapshot; MAX_BANDS],
}

impl Default for FrameTelemetry {
    fn default() -> Self {
        Self {
            modulator_rms_db: -120.0,
            carrier_rms_db: -120.0,
            output_rms_db: -120.0,
            output_peak_db: -120.0,
            spectral_centroid_hz: 0.0,
            spectral_flatness: 0.0,
            unvoiced_ratio: 0.0,
            active_band_count: 0,
            auto_gain_db: 0.0,
            freeze_active: false,
            sibilance_level: 0.0,
            clipped_samples: 0,
            total_frames_processed: 0,
            band_snapshots: [BandSnapshot::default(); MAX_BANDS],
        }
    }
}

pub fn compute_band_centers(
    band_count: usize,
    low_freq_hz: f32,
    high_freq_hz: f32,
    spacing: BandSpacing,
    out: &mut [f32; MAX_BANDS],
) -> Result<(), VocoderError> {
    if band_count < MIN_BANDS || band_count > MAX_BANDS {
        return Err(VocoderError::InvalidBandCount);
    }
    if !is_finite_f32(low_freq_hz)
        || !is_finite_f32(high_freq_hz)
        || low_freq_hz < MIN_FREQ_HZ
        || high_freq_hz <= low_freq_hz
    {
        return Err(VocoderError::InvalidFrequencyRange);
    }
    let denom = if band_count > 1 {
        (band_count - 1) as f32
    } else {
        1.0
    };
    for i in 0..MAX_BANDS {
        if i >= band_count {
            out[i] = 0.0;
            continue;
        }
        let t = (i as f32) / denom;
        out[i] = match spacing {
            BandSpacing::Linear => low_freq_hz + (high_freq_hz - low_freq_hz) * t,
            BandSpacing::Logarithmic => {
                let lo = ln_f32(low_freq_hz);
                let hi = ln_f32(high_freq_hz);
                exp_f32(lo + (hi - lo) * t)
            }
            BandSpacing::Mel => {
                let lo = hz_to_mel(low_freq_hz);
                let hi = hz_to_mel(high_freq_hz);
                mel_to_hz(lo + (hi - lo) * t)
            }
            BandSpacing::Erb => {
                let lo = hz_to_erb(low_freq_hz);
                let hi = hz_to_erb(high_freq_hz);
                erb_to_hz(lo + (hi - lo) * t)
            }
            BandSpacing::Bark => {
                let lo = hz_to_bark(low_freq_hz);
                let hi = hz_to_bark(high_freq_hz);
                bark_to_hz(lo + (hi - lo) * t)
            }
        };
    }
    Ok(())
}

fn equal_power_pan(pan_minus1_to_1: f32) -> (f32, f32) {
    let p = clamp_f32(pan_minus1_to_1, -1.0, 1.0);
    let angle = (p + 1.0) * 0.25 * PI;
    (cos_f32(angle), sin_f32(angle))
}

#[derive(Clone, Copy, Debug)]
pub struct VocoderChannelBankProcessor {
    config: VocoderConfig,
    bands: [BandChannel; MAX_BANDS],
    carrier_osc: CarrierOscillatorBank,
    sibilance: SibilanceProcessor,
    mod_rms_sq: f32,
    car_rms_sq: f32,
    out_rms_sq: f32,
    out_peak: f32,
    meter_coeff: f32,
    drive_linear: f32,
    output_gain_linear: f32,
    auto_gain_linear: f32,
    gate_thresh_lin: f32,
    clipped_samples: u64,
    total_frames: u64,
    last_spectral_centroid: f32,
    last_spectral_flatness: f32,
    last_unvoiced_ratio: f32,
    has_solo: bool,
}

impl VocoderChannelBankProcessor {
    pub fn new(config: VocoderConfig) -> Result<Self, VocoderError> {
        config.validate()?;
        let mut proc = Self {
            config,
            bands: [BandChannel::default(); MAX_BANDS],
            carrier_osc: CarrierOscillatorBank::new(config.sample_rate),
            sibilance: SibilanceProcessor::new(config.sample_rate),
            mod_rms_sq: 0.0,
            car_rms_sq: 0.0,
            out_rms_sq: 0.0,
            out_peak: 0.0,
            meter_coeff: 0.999,
            drive_linear: 1.0,
            output_gain_linear: 1.0,
            auto_gain_linear: 1.0,
            gate_thresh_lin: 0.001,
            clipped_samples: 0,
            total_frames: 0,
            last_spectral_centroid: 0.0,
            last_spectral_flatness: 0.0,
            last_unvoiced_ratio: 0.0,
            has_solo: false,
        };
        proc.rebuild_bank()?;
        Ok(proc)
    }

    pub fn config(&self) -> &VocoderConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: VocoderConfig) -> Result<(), VocoderError> {
        config.validate()?;
        self.config = config;
        self.rebuild_bank()
    }

    fn rebuild_bank(&mut self) -> Result<(), VocoderError> {
        self.config.validate()?;
        let mut centers = [0.0f32; MAX_BANDS];
        compute_band_centers(
            self.config.band_count,
            self.config.low_freq_hz,
            self.config.high_freq_hz,
            self.config.spacing,
            &mut centers,
        )?;

        let formant_ratio = semitones_to_ratio(self.config.formant_shift_semitones);
        let pivot = sqrt_f32(self.config.low_freq_hz * self.config.high_freq_hz);
        let nyquist = self.config.sample_rate * 0.48;
        let band_count = self.config.band_count;

        for i in 0..MAX_BANDS {
            if i >= band_count {
                self.bands[i].muted = true;
                continue;
            }
            let analysis_f = centers[i];
            let shifted_idx = (i as i32 + self.config.carrier_shift_bands)
                .clamp(0, (band_count as i32) - 1) as usize;
            let base_synth = centers[shifted_idx];
            let norm_pos = if band_count > 1 {
                (i as f32) / ((band_count - 1) as f32) - 0.5
            } else {
                0.0
            };
            let warp_factor = pow_f32(2.0, self.config.formant_warp * norm_pos);
            let synth_f = clamp_f32(
                base_synth * formant_ratio * warp_factor,
                MIN_FREQ_HZ,
                nyquist,
            );

            let prev_f = if i == 0 {
                max_f32(analysis_f * 0.7, MIN_FREQ_HZ)
            } else {
                centers[i - 1]
            };
            let next_f = if i + 1 >= band_count {
                min_f32(analysis_f * 1.4, nyquist)
            } else {
                centers[i + 1]
            };
            self.bands[i].low_edge_hz = sqrt_f32(prev_f * analysis_f);
            self.bands[i].high_edge_hz = sqrt_f32(analysis_f * next_f);

            let octaves = log2_f32(max_f32(analysis_f, MIN_FREQ_HZ) / max_f32(pivot, MIN_FREQ_HZ));
            let tilt_db = clamp_f32(octaves * self.config.filter_tilt_db_per_oct, -18.0, 18.0);
            self.bands[i].tilt_gain = db_to_linear(tilt_db);

            self.bands[i].configure_filters(
                self.config.sample_rate,
                analysis_f,
                synth_f,
                self.config.analysis_q,
                self.config.synthesis_q,
                self.config.topology,
            );
            self.bands[i].envelope.configure(
                self.config.sample_rate,
                self.config.attack_ms,
                self.config.release_ms,
                self.config.hold_ms,
                self.config.rms_window_ms,
                self.config.env_smoothing_ratio,
                self.config.envelope_mode,
            );
            self.bands[i].carrier_envelope.configure(
                self.config.sample_rate,
                self.config.attack_ms,
                self.config.release_ms,
                self.config.hold_ms,
                self.config.rms_window_ms,
                self.config.env_smoothing_ratio,
                EnvelopeDetectorMode::Rms,
            );
        }

        self.update_stereo_pan_table();
        self.update_solo_flag();
        self.carrier_osc.configure(&self.config);
        self.sibilance.configure(&self.config);
        self.meter_coeff = exp_f32(-1.0 / (0.08 * self.config.sample_rate));
        self.drive_linear = db_to_linear(self.config.output_drive_db);
        self.output_gain_linear = db_to_linear(self.config.output_gain_db);
        self.gate_thresh_lin = db_to_linear(self.config.gate_threshold_db);
        self.auto_gain_linear = if self.config.auto_gain_compensation {
            let norm = sqrt_f32(16.0 / (band_count as f32));
            let q_comp = sqrt_f32(self.config.synthesis_q / 4.5);
            clamp_f32(norm * q_comp * 1.35, 0.35, 4.0)
        } else {
            1.0
        };
        Ok(())
    }

    fn update_stereo_pan_table(&mut self) {
        let count = self.config.band_count;
        let width = clamp_f32(self.config.stereo_width, 0.0, 2.0);
        let spread = clamp_f32(width * 0.5, 0.0, 1.0);
        for i in 0..count {
            let pan = if let Some(p) = self.bands[i].custom_pan {
                clamp_f32(p, -1.0, 1.0)
            } else {
                match self.config.stereo_mode {
                    StereoFieldMode::Mono => 0.0,
                    StereoFieldMode::MidSideSpread => {
                        let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                        sign * spread * 0.65
                    }
                    StereoFieldMode::AlternatingPan => {
                        let sign = if i % 2 == 0 { -1.0 } else { 1.0 };
                        sign * spread
                    }
                    StereoFieldMode::ProgressivePan => {
                        let t = if count > 1 {
                            (i as f32) / ((count - 1) as f32)
                        } else {
                            0.5
                        };
                        (2.0 * t - 1.0) * spread
                    }
                }
            };
            let (pl, pr) = equal_power_pan(pan);
            self.bands[i].pan_left = pl;
            self.bands[i].pan_right = pr;
        }
    }

    fn update_solo_flag(&mut self) {
        let mut any = false;
        for i in 0..self.config.band_count {
            if self.bands[i].soloed {
                any = true;
                break;
            }
        }
        self.has_solo = any;
    }

    pub fn reset(&mut self) {
        for i in 0..MAX_BANDS {
            self.bands[i].reset();
        }
        self.carrier_osc.reset();
        self.sibilance.reset();
        self.mod_rms_sq = 0.0;
        self.car_rms_sq = 0.0;
        self.out_rms_sq = 0.0;
        self.out_peak = 0.0;
        self.clipped_samples = 0;
        self.total_frames = 0;
        self.last_spectral_centroid = 0.0;
        self.last_spectral_flatness = 0.0;
        self.last_unvoiced_ratio = 0.0;
    }

    pub fn set_formant_shift_semitones(&mut self, semitones: f32) -> Result<(), VocoderError> {
        if !is_finite_f32(semitones) || abs_f32(semitones) > MAX_FORMANT_SEMITONES {
            return Err(VocoderError::InvalidFormantShift);
        }
        self.config.formant_shift_semitones = semitones;
        self.rebuild_bank()
    }

    pub fn set_carrier_freq_hz(&mut self, freq_hz: f32) -> Result<(), VocoderError> {
        let nyquist = self.config.sample_rate * 0.48;
        if !is_finite_f32(freq_hz) || freq_hz < MIN_FREQ_HZ || freq_hz > nyquist * 0.5 {
            return Err(VocoderError::InvalidCarrierParameter);
        }
        self.config.carrier_freq_hz = freq_hz;
        self.carrier_osc.configure(&self.config);
        Ok(())
    }

    pub fn set_carrier_mode(&mut self, mode: CarrierSourceMode) {
        self.config.carrier_mode = mode;
        self.carrier_osc.configure(&self.config);
    }

    pub fn set_attack_release_ms(
        &mut self,
        attack_ms: f32,
        release_ms: f32,
    ) -> Result<(), VocoderError> {
        if !is_finite_f32(attack_ms)
            || !is_finite_f32(release_ms)
            || attack_ms < MIN_ENV_MS
            || attack_ms > MAX_ENV_MS
            || release_ms < MIN_ENV_MS
            || release_ms > MAX_ENV_MS
        {
            return Err(VocoderError::InvalidEnvelopeTime);
        }
        self.config.attack_ms = attack_ms;
        self.config.release_ms = release_ms;
        for i in 0..self.config.band_count {
            self.bands[i].envelope.configure(
                self.config.sample_rate,
                attack_ms,
                release_ms,
                self.config.hold_ms,
                self.config.rms_window_ms,
                self.config.env_smoothing_ratio,
                self.config.envelope_mode,
            );
        }
        Ok(())
    }

    pub fn set_dry_wet_mix(&mut self, mix: f32) -> Result<(), VocoderError> {
        if !is_finite_f32(mix) || mix < 0.0 || mix > 1.0 {
            return Err(VocoderError::InvalidGainOrMix);
        }
        self.config.dry_wet_mix = mix;
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, gain_db: f32) -> Result<(), VocoderError> {
        if !is_finite_f32(gain_db) || gain_db < MIN_GAIN_DB || gain_db > MAX_GAIN_DB {
            return Err(VocoderError::InvalidGainOrMix);
        }
        self.config.output_gain_db = gain_db;
        self.output_gain_linear = db_to_linear(gain_db);
        Ok(())
    }

    pub fn set_stereo_width(&mut self, width: f32) -> Result<(), VocoderError> {
        if !is_finite_f32(width) || width < 0.0 || width > 2.0 {
            return Err(VocoderError::InvalidStereoWidth);
        }
        self.config.stereo_width = width;
        self.update_stereo_pan_table();
        Ok(())
    }

    pub fn set_sibilance_gain_db(&mut self, gain_db: f32) -> Result<(), VocoderError> {
        if !is_finite_f32(gain_db) || gain_db < MIN_GAIN_DB || gain_db > MAX_GAIN_DB {
            return Err(VocoderError::InvalidSibilanceConfig);
        }
        self.config.sibilance_gain_db = gain_db;
        self.sibilance.configure(&self.config);
        Ok(())
    }

    pub fn set_freeze(&mut self, enabled: bool) {
        if enabled && !self.config.freeze_enabled {
            self.capture_frozen_envelopes();
        }
        self.config.freeze_enabled = enabled;
    }

    pub fn capture_frozen_envelopes(&mut self) {
        for i in 0..self.config.band_count {
            self.bands[i].frozen_env = self.bands[i].envelope.value;
        }
    }

    pub fn frozen_envelopes(&self, out: &mut [f32; MAX_BANDS]) {
        for i in 0..MAX_BANDS {
            out[i] = if i < self.config.band_count {
                self.bands[i].frozen_env
            } else {
                0.0
            };
        }
    }

    pub fn restore_frozen_envelopes(
        &mut self,
        values: &[f32; MAX_BANDS],
    ) -> Result<(), VocoderError> {
        for i in 0..self.config.band_count {
            if !is_finite_f32(values[i]) || values[i] < 0.0 {
                return Err(VocoderError::NonFiniteInput);
            }
            self.bands[i].frozen_env = values[i];
        }
        Ok(())
    }

    pub fn set_band_trim_db(
        &mut self,
        band_index: usize,
        trim_db: f32,
    ) -> Result<(), VocoderError> {
        if band_index >= self.config.band_count {
            return Err(VocoderError::InvalidBandIndex);
        }
        if !is_finite_f32(trim_db) || trim_db < MIN_BAND_TRIM_DB || trim_db > MAX_BAND_TRIM_DB {
            return Err(VocoderError::InvalidGainOrMix);
        }
        self.bands[band_index].trim_gain = db_to_linear(trim_db);
        Ok(())
    }

    pub fn set_band_mute(&mut self, band_index: usize, muted: bool) -> Result<(), VocoderError> {
        if band_index >= self.config.band_count {
            return Err(VocoderError::InvalidBandIndex);
        }
        self.bands[band_index].muted = muted;
        Ok(())
    }

    pub fn set_band_solo(&mut self, band_index: usize, soloed: bool) -> Result<(), VocoderError> {
        if band_index >= self.config.band_count {
            return Err(VocoderError::InvalidBandIndex);
        }
        self.bands[band_index].soloed = soloed;
        self.update_solo_flag();
        Ok(())
    }

    pub fn set_band_pan(
        &mut self,
        band_index: usize,
        pan: Option<f32>,
    ) -> Result<(), VocoderError> {
        if band_index >= self.config.band_count {
            return Err(VocoderError::InvalidBandIndex);
        }
        if let Some(p) = pan {
            if !is_finite_f32(p) || p < -1.0 || p > 1.0 {
                return Err(VocoderError::InvalidStereoWidth);
            }
        }
        self.bands[band_index].custom_pan = pan;
        self.update_stereo_pan_table();
        Ok(())
    }

    #[inline]
    fn apply_gate(&self, env: f32) -> f32 {
        if env <= self.gate_thresh_lin {
            let ratio = self.config.gate_ratio;
            let norm = env / max_f32(self.gate_thresh_lin, ENV_FLOOR);
            env * pow_f32(max_f32(norm, 0.0), ratio - 1.0)
        } else {
            env
        }
    }

    #[inline]
    fn modulate_band(&self, env: f32, carrier_band: f32) -> f32 {
        let depth = self.config.mod_depth;
        match self.config.modulation_mode {
            ModulationMode::Multiply => carrier_band * (1.0 - depth + env * depth),
            ModulationMode::CrossSynthWeighted => {
                let shaped = sqrt_f32(max_f32(env, 0.0)) * 0.7 + env * 0.3;
                carrier_band * (1.0 - depth + shaped * depth)
            }
            ModulationMode::CompressorSidechain => {
                let lift = max_f32(env, 0.0);
                let comp = lift / (1.0 + lift * 2.0);
                carrier_band * (1.0 - depth + comp * 1.8 * depth)
            }
            ModulationMode::RingHybrid => {
                let ring = env * carrier_band * 0.75
                    + abs_f32(env - abs_f32(carrier_band)) * 0.15 * carrier_band;
                carrier_band * (1.0 - depth) + ring * depth
            }
        }
    }

    #[inline]
    pub fn process_sample(&mut self, modulator: f32, carrier_ext: f32) -> (f32, f32) {
        let mod_in = flush_denormal(modulator);
        let car_in = self.carrier_osc.next_sample(carrier_ext);
        let sib = self.sibilance.process(mod_in);

        let mut wet_l = 0.0;
        let mut wet_r = 0.0;
        let mut centroid_num = 0.0;
        let mut env_sum = 0.0;
        let mut log_env_sum = 0.0;
        let band_count = self.config.band_count;
        let freeze = self.config.freeze_enabled;

        for i in 0..band_count {
            let live_env = self.bands[i].analyze_sample(mod_in);
            let raw_env = if freeze {
                self.bands[i].frozen_env
            } else {
                live_env
            };
            let gated_env = self.apply_gate(raw_env);
            let carrier_band = self.bands[i].synthesize_sample(car_in);

            let active = if self.has_solo {
                self.bands[i].soloed && !self.bands[i].muted
            } else {
                !self.bands[i].muted
            };

            let gain = gated_env * self.bands[i].tilt_gain * self.bands[i].trim_gain;
            self.bands[i].last_gain = gain;
            if active {
                let mod_out = self.modulate_band(gated_env, carrier_band)
                    * self.bands[i].tilt_gain
                    * self.bands[i].trim_gain;
                let clipped = abs_f32(mod_out) > 1.0;
                self.bands[i].last_clipped = clipped;
                wet_l += mod_out * self.bands[i].pan_left;
                wet_r += mod_out * self.bands[i].pan_right;
            } else {
                self.bands[i].last_clipped = false;
            }

            let e_pos = max_f32(raw_env, ENV_FLOOR);
            centroid_num += e_pos * self.bands[i].center_hz;
            env_sum += e_pos;
            log_env_sum += ln_f32(e_pos);
        }

        let sib_gain = INV_SQRT_2;
        wet_l = (wet_l + sib * sib_gain) * self.auto_gain_linear;
        wet_r = (wet_r + sib * sib_gain) * self.auto_gain_linear;

        if self.config.output_drive_db > 0.01 {
            let norm = max_f32(tanh_f32(self.drive_linear), 0.1);
            wet_l = tanh_f32(wet_l * self.drive_linear) / norm;
            wet_r = tanh_f32(wet_r * self.drive_linear) / norm;
        }

        let mix = self.config.dry_wet_mix;
        let out_l = (car_in * (1.0 - mix) + wet_l * mix) * self.output_gain_linear;
        let out_r = (car_in * (1.0 - mix) + wet_r * mix) * self.output_gain_linear;
        let final_l = flush_denormal(out_l);
        let final_r = flush_denormal(out_r);

        if abs_f32(final_l) > 1.0 || abs_f32(final_r) > 1.0 {
            self.clipped_samples += 1;
        }

        let c = self.meter_coeff;
        self.mod_rms_sq = flush_denormal(c * self.mod_rms_sq + (1.0 - c) * mod_in * mod_in);
        self.car_rms_sq = flush_denormal(c * self.car_rms_sq + (1.0 - c) * car_in * car_in);
        let out_mono_sq = 0.5 * (final_l * final_l + final_r * final_r);
        self.out_rms_sq = flush_denormal(c * self.out_rms_sq + (1.0 - c) * out_mono_sq);
        let peak = max_f32(abs_f32(final_l), abs_f32(final_r));
        self.out_peak = if peak > self.out_peak {
            peak
        } else {
            self.out_peak * c
        };

        if env_sum > ENV_FLOOR {
            self.last_spectral_centroid = centroid_num / env_sum;
            let geom_mean = exp_f32(log_env_sum / (band_count as f32));
            let arith_mean = env_sum / (band_count as f32);
            self.last_spectral_flatness =
                clamp_f32(geom_mean / max_f32(arith_mean, ENV_FLOOR), 0.0, 1.0);
        }
        self.last_unvoiced_ratio = self.sibilance.level();
        self.total_frames += 1;

        (final_l, final_r)
    }

    pub fn process_block(
        &mut self,
        modulator: &[f32],
        carrier_ext: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<usize, VocoderError> {
        let len = modulator.len();
        if len == 0 || len > MAX_BLOCK_SIZE {
            return Err(VocoderError::InvalidBlockSize);
        }
        if carrier_ext.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(VocoderError::InvalidBufferLength);
        }
        for i in 0..len {
            if !is_finite_f32(modulator[i]) || !is_finite_f32(carrier_ext[i]) {
                return Err(VocoderError::NonFiniteInput);
            }
        }
        for i in 0..len {
            let (l, r) = self.process_sample(modulator[i], carrier_ext[i]);
            out_l[i] = l;
            out_r[i] = r;
        }
        Ok(len)
    }

    pub fn process_block_stereo(
        &mut self,
        mod_l: &[f32],
        mod_r: &[f32],
        car_l: &[f32],
        car_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<usize, VocoderError> {
        let len = mod_l.len();
        if len == 0 || len > MAX_BLOCK_SIZE {
            return Err(VocoderError::InvalidBlockSize);
        }
        if mod_r.len() != len
            || car_l.len() != len
            || car_r.len() != len
            || out_l.len() != len
            || out_r.len() != len
        {
            return Err(VocoderError::InvalidBufferLength);
        }
        for i in 0..len {
            if !is_finite_f32(mod_l[i])
                || !is_finite_f32(mod_r[i])
                || !is_finite_f32(car_l[i])
                || !is_finite_f32(car_r[i])
            {
                return Err(VocoderError::NonFiniteInput);
            }
        }
        for i in 0..len {
            let mod_mono = 0.5 * (mod_l[i] + mod_r[i]);
            let car_mono = 0.5 * (car_l[i] + car_r[i]);
            let (l, r) = self.process_sample(mod_mono, car_mono);
            out_l[i] = l;
            out_r[i] = r;
        }
        Ok(len)
    }

    pub fn analyze_block(&mut self, modulator: &[f32]) -> Result<(), VocoderError> {
        let len = modulator.len();
        if len == 0 || len > MAX_BLOCK_SIZE {
            return Err(VocoderError::InvalidBlockSize);
        }
        for i in 0..len {
            if !is_finite_f32(modulator[i]) {
                return Err(VocoderError::NonFiniteInput);
            }
        }
        for i in 0..len {
            let m = flush_denormal(modulator[i]);
            let _ = self.sibilance.process(m);
            for b in 0..self.config.band_count {
                let _ = self.bands[b].analyze_sample(m);
            }
        }
        Ok(())
    }

    pub fn band_magnitude_db(
        &self,
        band_index: usize,
        freq_hz: f32,
        synthesis: bool,
    ) -> Result<f32, VocoderError> {
        if band_index >= self.config.band_count {
            return Err(VocoderError::InvalidBandIndex);
        }
        if !is_finite_f32(freq_hz) || freq_hz <= 0.0 {
            return Err(VocoderError::InvalidFrequencyRange);
        }
        Ok(self.bands[band_index].magnitude_db(self.config.sample_rate, freq_hz, synthesis))
    }

    pub fn composite_magnitude_db(&self, freq_hz: f32, synthesis: bool) -> f32 {
        let f = clamp_f32(freq_hz, 1.0, self.config.sample_rate * 0.499);
        let mut energy_sum = 0.0;
        for i in 0..self.config.band_count {
            if !self.bands[i].muted {
                let db = self.bands[i].magnitude_db(self.config.sample_rate, f, synthesis);
                let lin = db_to_linear(db) * self.bands[i].tilt_gain * self.bands[i].trim_gain;
                energy_sum += lin * lin;
            }
        }
        linear_to_db(sqrt_f32(max_f32(energy_sum, ENV_FLOOR)))
    }

    pub fn band_envelope(&self, band_index: usize) -> Result<f32, VocoderError> {
        if band_index >= self.config.band_count {
            return Err(VocoderError::InvalidBandIndex);
        }
        Ok(if self.config.freeze_enabled {
            self.bands[band_index].frozen_env
        } else {
            self.bands[band_index].envelope.value
        })
    }

    pub fn telemetry(&self) -> FrameTelemetry {
        let mut snapshots = [BandSnapshot::default(); MAX_BANDS];
        let mut active_count = 0usize;
        for i in 0..self.config.band_count {
            let is_active = if self.has_solo {
                self.bands[i].soloed && !self.bands[i].muted
            } else {
                !self.bands[i].muted
            };
            if is_active {
                active_count += 1;
            }
            snapshots[i] = BandSnapshot {
                center_hz: self.bands[i].center_hz,
                target_center_hz: self.bands[i].target_center_hz,
                modulator_env: self.bands[i].envelope.value,
                carrier_env: self.bands[i].carrier_envelope.value,
                gain_applied: self.bands[i].last_gain,
                pan_left: self.bands[i].pan_left,
                pan_right: self.bands[i].pan_right,
                is_active,
                is_clipped: self.bands[i].last_clipped,
            };
        }

        FrameTelemetry {
            modulator_rms_db: linear_to_db(sqrt_f32(self.mod_rms_sq)),
            carrier_rms_db: linear_to_db(sqrt_f32(self.car_rms_sq)),
            output_rms_db: linear_to_db(sqrt_f32(self.out_rms_sq)),
            output_peak_db: linear_to_db(self.out_peak),
            spectral_centroid_hz: self.last_spectral_centroid,
            spectral_flatness: self.last_spectral_flatness,
            unvoiced_ratio: self.last_unvoiced_ratio,
            active_band_count: active_count,
            auto_gain_db: linear_to_db(self.auto_gain_linear),
            freeze_active: self.config.freeze_enabled,
            sibilance_level: self.sibilance.level(),
            clipped_samples: self.clipped_samples,
            total_frames_processed: self.total_frames,
            band_snapshots: snapshots,
        }
    }

    pub fn state_checksum(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let prime: u64 = 0x0000_0100_0000_01b3;
        let mut mix = |bits: u32| {
            hash ^= bits as u64;
            hash = hash.wrapping_mul(prime);
        };
        mix(self.config.band_count as u32);
        mix(self.mod_rms_sq.to_bits());
        mix(self.car_rms_sq.to_bits());
        mix(self.out_rms_sq.to_bits());
        mix(self.out_peak.to_bits());
        for i in 0..self.config.band_count {
            mix(self.bands[i].envelope.value.to_bits());
            mix(self.bands[i].last_gain.to_bits());
        }
        mix((self.total_frames & 0xffff_ffff) as u32);
        hash
    }
}

#[cfg(test)]
mod tests;
