#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, LN_2, LN_10, PI, SQRT_2, TAU};
use core::fmt;

const MIN_TAPS: usize = 3;
const MAX_TAPS: usize = 513;
const MAX_GROUP_DELAY: usize = (MAX_TAPS - 1) / 2;
const MAX_EQ_BANDS: usize = 8;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_KAISER_BETA: f64 = 20.0;
const MIN_STOPBAND_ATTENUATION_DB: f64 = 0.0;
const MAX_STOPBAND_ATTENUATION_DB: f64 = 180.0;
const MIN_GAIN_DB: f64 = -36.0;
const MAX_GAIN_DB: f64 = 24.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const GAIN_EPSILON: f64 = 1.0e-12;
const MIN_DB_FLOOR: f64 = -240.0;
const TAN_FRAC_PI_8: f64 = 0.414_213_562_373_095_048_8;

pub fn min_taps() -> usize {
    MIN_TAPS
}

pub fn max_taps() -> usize {
    MAX_TAPS
}

pub fn max_group_delay_samples() -> usize {
    MAX_GROUP_DELAY
}

pub fn max_eq_bands() -> usize {
    MAX_EQ_BANDS
}

pub fn min_sample_rate_hz() -> f64 {
    MIN_SAMPLE_RATE_HZ
}

pub fn max_sample_rate_hz() -> f64 {
    MAX_SAMPLE_RATE_HZ
}

pub fn max_kaiser_beta() -> f64 {
    MAX_KAISER_BETA
}

pub fn min_gain_db() -> f64 {
    MIN_GAIN_DB
}

pub fn max_gain_db() -> f64 {
    MAX_GAIN_DB
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FirEqError {
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidTapCount {
        taps: usize,
    },
    InvalidCutoffFrequency {
        cutoff_hz: f64,
        nyquist_hz: f64,
    },
    InvalidBandRange {
        low_cutoff_hz: f64,
        high_cutoff_hz: f64,
    },
    InvalidKaiserBeta {
        beta: f64,
    },
    InvalidStopbandAttenuation {
        attenuation_db: f64,
    },
    InvalidTransitionWidth {
        transition_width_hz: f64,
        nyquist_hz: f64,
    },
    InvalidGainDb {
        gain_db: f64,
    },
    InvalidWetMix {
        wet_mix: f64,
    },
    InvalidBandCount {
        band_count: usize,
    },
    InvalidGroupDelay {
        delay_samples: usize,
    },
    InvalidQueryFrequency {
        freq_hz: f64,
        nyquist_hz: f64,
    },
    ZeroReferenceGain,
    NonFiniteCoefficient,
    BufferLengthMismatch {
        expected: usize,
        actual: usize,
    },
}

impl fmt::Display for FirEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            FirEqError::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率无效：{sample_rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz"
            ),
            FirEqError::InvalidTapCount { taps } => write!(
                f,
                "滤波器抽头数无效：{taps}，必须为 {MIN_TAPS} 至 {MAX_TAPS} 之间的奇数"
            ),
            FirEqError::InvalidCutoffFrequency {
                cutoff_hz,
                nyquist_hz,
            } => write!(
                f,
                "截止频率无效：{cutoff_hz} Hz，必须严格位于 0 与奈奎斯特频率 {nyquist_hz} Hz 之间"
            ),
            FirEqError::InvalidBandRange {
                low_cutoff_hz,
                high_cutoff_hz,
            } => write!(
                f,
                "频带范围无效：下限截止频率 {low_cutoff_hz} Hz 必须严格小于上限截止频率 {high_cutoff_hz} Hz"
            ),
            FirEqError::InvalidKaiserBeta { beta } => write!(
                f,
                "凯泽窗形状参数无效：{beta}，允许范围为 0.0 至 {MAX_KAISER_BETA}"
            ),
            FirEqError::InvalidStopbandAttenuation { attenuation_db } => write!(
                f,
                "阻带衰减参数无效：{attenuation_db} dB，允许范围为 {MIN_STOPBAND_ATTENUATION_DB} 至 {MAX_STOPBAND_ATTENUATION_DB} dB"
            ),
            FirEqError::InvalidTransitionWidth {
                transition_width_hz,
                nyquist_hz,
            } => write!(
                f,
                "过渡带宽度无效：{transition_width_hz} Hz，必须严格位于 0 与 {nyquist_hz} Hz 之间"
            ),
            FirEqError::InvalidGainDb { gain_db } => write!(
                f,
                "增益参数无效：{gain_db} dB，允许范围为 {MIN_GAIN_DB} 至 {MAX_GAIN_DB} dB"
            ),
            FirEqError::InvalidWetMix { wet_mix } => {
                write!(f, "干湿混合比无效：{wet_mix}，允许范围为 0.0 至 1.0")
            }
            FirEqError::InvalidBandCount { band_count } => write!(
                f,
                "均衡器频段数量无效：{band_count}，允许范围为 1 至 {MAX_EQ_BANDS}"
            ),
            FirEqError::InvalidGroupDelay { delay_samples } => write!(
                f,
                "群延迟补偿样本数无效：{delay_samples}，允许上限为 {MAX_GROUP_DELAY}"
            ),
            FirEqError::InvalidQueryFrequency {
                freq_hz,
                nyquist_hz,
            } => write!(
                f,
                "频响查询频率无效：{freq_hz} Hz，允许范围为 0.0 至 {nyquist_hz} Hz"
            ),
            FirEqError::ZeroReferenceGain => {
                write!(f, "基准通带增益过小，无法执行安全的单位增益归一化")
            }
            FirEqError::NonFiniteCoefficient => {
                write!(f, "滤波器核系数包含非有限数值，设计被中止")
            }
            FirEqError::BufferLengthMismatch { expected, actual } => write!(
                f,
                "音频缓冲区长度不匹配：期望 {expected} 样本，实际为 {actual} 样本"
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowFunction {
    Hann,
    Hamming,
    BlackmanHarris,
    Kaiser { beta: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FilterTopology {
    LowPass {
        cutoff_hz: f64,
    },
    HighPass {
        cutoff_hz: f64,
    },
    BandPass {
        low_cutoff_hz: f64,
        high_cutoff_hz: f64,
    },
    BandStop {
        low_cutoff_hz: f64,
        high_cutoff_hz: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizationMode {
    None,
    UnityDcGain,
    UnityNyquistGain,
    UnityCenterFrequencyGain,
    AutoPassbandUnity,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FirKernelConfig {
    pub sample_rate_hz: f64,
    pub taps: usize,
    pub topology: FilterTopology,
    pub window: WindowFunction,
    pub normalization: NormalizationMode,
    pub output_gain_db: f64,
}

impl FirKernelConfig {
    pub fn low_pass(
        sample_rate_hz: f64,
        taps: usize,
        cutoff_hz: f64,
        window: WindowFunction,
    ) -> Self {
        Self {
            sample_rate_hz,
            taps,
            topology: FilterTopology::LowPass { cutoff_hz },
            window,
            normalization: NormalizationMode::AutoPassbandUnity,
            output_gain_db: 0.0,
        }
    }

    pub fn high_pass(
        sample_rate_hz: f64,
        taps: usize,
        cutoff_hz: f64,
        window: WindowFunction,
    ) -> Self {
        Self {
            sample_rate_hz,
            taps,
            topology: FilterTopology::HighPass { cutoff_hz },
            window,
            normalization: NormalizationMode::AutoPassbandUnity,
            output_gain_db: 0.0,
        }
    }

    pub fn band_pass(
        sample_rate_hz: f64,
        taps: usize,
        low_cutoff_hz: f64,
        high_cutoff_hz: f64,
        window: WindowFunction,
    ) -> Self {
        Self {
            sample_rate_hz,
            taps,
            topology: FilterTopology::BandPass {
                low_cutoff_hz,
                high_cutoff_hz,
            },
            window,
            normalization: NormalizationMode::AutoPassbandUnity,
            output_gain_db: 0.0,
        }
    }

    pub fn band_stop(
        sample_rate_hz: f64,
        taps: usize,
        low_cutoff_hz: f64,
        high_cutoff_hz: f64,
        window: WindowFunction,
    ) -> Self {
        Self {
            sample_rate_hz,
            taps,
            topology: FilterTopology::BandStop {
                low_cutoff_hz,
                high_cutoff_hz,
            },
            window,
            normalization: NormalizationMode::AutoPassbandUnity,
            output_gain_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EqBandShape {
    LowShelf {
        cutoff_hz: f64,
        gain_db: f64,
    },
    HighShelf {
        cutoff_hz: f64,
        gain_db: f64,
    },
    BandPeak {
        low_cutoff_hz: f64,
        high_cutoff_hz: f64,
        gain_db: f64,
    },
    LowCut {
        cutoff_hz: f64,
    },
    HighCut {
        cutoff_hz: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FirEqBandConfig {
    pub enabled: bool,
    pub shape: EqBandShape,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearPhaseFirEqConfig {
    pub sample_rate_hz: f64,
    pub taps: usize,
    pub window: WindowFunction,
    pub bands: [FirEqBandConfig; MAX_EQ_BANDS],
    pub band_count: usize,
    pub output_gain_db: f64,
    pub normalize_dc: bool,
}

impl LinearPhaseFirEqConfig {
    pub fn new(sample_rate_hz: f64, taps: usize, window: WindowFunction) -> Self {
        let placeholder = FirEqBandConfig {
            enabled: false,
            shape: EqBandShape::LowShelf {
                cutoff_hz: 200.0,
                gain_db: 0.0,
            },
        };
        Self {
            sample_rate_hz,
            taps,
            window,
            bands: [placeholder; MAX_EQ_BANDS],
            band_count: 0,
            output_gain_db: 0.0,
            normalize_dc: false,
        }
    }

    pub fn add_band(&mut self, band: FirEqBandConfig) -> Result<(), FirEqError> {
        if self.band_count >= MAX_EQ_BANDS {
            return Err(FirEqError::InvalidBandCount {
                band_count: self.band_count + 1,
            });
        }
        self.bands[self.band_count] = band;
        self.band_count += 1;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencyResponsePoint {
    pub freq_hz: f64,
    pub real: f64,
    pub imag: f64,
    pub magnitude: f64,
    pub magnitude_db: f64,
    pub phase_rad: f64,
    pub group_delay_samples: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FirKernel {
    coeffs: [f64; MAX_TAPS],
    taps: usize,
    sample_rate_hz: f64,
}

impl FirKernel {
    pub fn design(config: FirKernelConfig) -> Result<Self, FirEqError> {
        validate_sample_rate(config.sample_rate_hz)?;
        validate_taps(config.taps)?;
        validate_window(config.window)?;
        validate_gain_db(config.output_gain_db)?;

        let nyquist = config.sample_rate_hz * 0.5;
        let mut coeffs = [0.0; MAX_TAPS];

        match config.topology {
            FilterTopology::LowPass { cutoff_hz } => {
                validate_cutoff(cutoff_hz, nyquist)?;
                build_windowed_lowpass(
                    &mut coeffs,
                    config.taps,
                    cutoff_hz / config.sample_rate_hz,
                    config.window,
                )?;
            }
            FilterTopology::HighPass { cutoff_hz } => {
                validate_cutoff(cutoff_hz, nyquist)?;
                build_windowed_lowpass(
                    &mut coeffs,
                    config.taps,
                    cutoff_hz / config.sample_rate_hz,
                    config.window,
                )?;
                normalize_dc_slice(&mut coeffs[..config.taps])?;
                spectral_invert_slice(&mut coeffs[..config.taps]);
            }
            FilterTopology::BandPass {
                low_cutoff_hz,
                high_cutoff_hz,
            } => {
                validate_band_cutoffs(low_cutoff_hz, high_cutoff_hz, nyquist)?;
                let mut low_lp = [0.0; MAX_TAPS];
                let mut high_lp = [0.0; MAX_TAPS];
                build_windowed_lowpass(
                    &mut low_lp,
                    config.taps,
                    low_cutoff_hz / config.sample_rate_hz,
                    config.window,
                )?;
                build_windowed_lowpass(
                    &mut high_lp,
                    config.taps,
                    high_cutoff_hz / config.sample_rate_hz,
                    config.window,
                )?;
                normalize_dc_slice(&mut low_lp[..config.taps])?;
                normalize_dc_slice(&mut high_lp[..config.taps])?;
                let mut i = 0usize;
                while i < config.taps {
                    coeffs[i] = high_lp[i] - low_lp[i];
                    i += 1;
                }
                enforce_even_symmetry(&mut coeffs[..config.taps]);
            }
            FilterTopology::BandStop {
                low_cutoff_hz,
                high_cutoff_hz,
            } => {
                validate_band_cutoffs(low_cutoff_hz, high_cutoff_hz, nyquist)?;
                let mut low_lp = [0.0; MAX_TAPS];
                let mut high_lp = [0.0; MAX_TAPS];
                build_windowed_lowpass(
                    &mut low_lp,
                    config.taps,
                    low_cutoff_hz / config.sample_rate_hz,
                    config.window,
                )?;
                build_windowed_lowpass(
                    &mut high_lp,
                    config.taps,
                    high_cutoff_hz / config.sample_rate_hz,
                    config.window,
                )?;
                normalize_dc_slice(&mut low_lp[..config.taps])?;
                normalize_dc_slice(&mut high_lp[..config.taps])?;
                let mut i = 0usize;
                while i < config.taps {
                    coeffs[i] = high_lp[i] - low_lp[i];
                    i += 1;
                }
                spectral_invert_slice(&mut coeffs[..config.taps]);
                enforce_even_symmetry(&mut coeffs[..config.taps]);
            }
        }

        let effective_norm = match config.normalization {
            NormalizationMode::AutoPassbandUnity => match config.topology {
                FilterTopology::LowPass { .. } | FilterTopology::BandStop { .. } => {
                    NormalizationMode::UnityDcGain
                }
                FilterTopology::HighPass { .. } => NormalizationMode::UnityNyquistGain,
                FilterTopology::BandPass { .. } => NormalizationMode::UnityCenterFrequencyGain,
            },
            other => other,
        };

        match effective_norm {
            NormalizationMode::None => {}
            NormalizationMode::UnityDcGain => {
                normalize_dc_slice(&mut coeffs[..config.taps])?;
            }
            NormalizationMode::UnityNyquistGain => {
                normalize_nyquist_slice(&mut coeffs[..config.taps])?;
            }
            NormalizationMode::UnityCenterFrequencyGain => {
                let ref_freq_hz = match config.topology {
                    FilterTopology::BandPass {
                        low_cutoff_hz,
                        high_cutoff_hz,
                    }
                    | FilterTopology::BandStop {
                        low_cutoff_hz,
                        high_cutoff_hz,
                    } => 0.5 * (low_cutoff_hz + high_cutoff_hz),
                    FilterTopology::LowPass { cutoff_hz } => cutoff_hz * 0.5,
                    FilterTopology::HighPass { cutoff_hz } => 0.5 * (cutoff_hz + nyquist),
                };
                normalize_at_frequency_slice(
                    &mut coeffs[..config.taps],
                    ref_freq_hz,
                    config.sample_rate_hz,
                )?;
            }
            NormalizationMode::AutoPassbandUnity => {}
        }

        let linear_gain = db_to_linear(config.output_gain_db);
        if (linear_gain - 1.0).abs() > 0.0 {
            let mut i = 0usize;
            while i < config.taps {
                coeffs[i] *= linear_gain;
                i += 1;
            }
        }

        enforce_even_symmetry(&mut coeffs[..config.taps]);
        verify_finite_slice(&coeffs[..config.taps])?;

        Ok(Self {
            coeffs,
            taps: config.taps,
            sample_rate_hz: config.sample_rate_hz,
        })
    }

    pub fn design_multi_band_eq(config: &LinearPhaseFirEqConfig) -> Result<Self, FirEqError> {
        validate_sample_rate(config.sample_rate_hz)?;
        validate_taps(config.taps)?;
        validate_window(config.window)?;
        validate_gain_db(config.output_gain_db)?;
        if config.band_count == 0 || config.band_count > MAX_EQ_BANDS {
            return Err(FirEqError::InvalidBandCount {
                band_count: config.band_count,
            });
        }

        let nyquist = config.sample_rate_hz * 0.5;
        let center = (config.taps - 1) / 2;
        let mut combined = [0.0; MAX_TAPS];
        combined[center] = 1.0;

        let mut band_idx = 0usize;
        while band_idx < config.band_count {
            let band = config.bands[band_idx];
            match band.shape {
                EqBandShape::LowShelf { cutoff_hz, gain_db } => {
                    validate_cutoff(cutoff_hz, nyquist)?;
                    validate_gain_db(gain_db)?;
                    if band.enabled && gain_db.abs() > GAIN_EPSILON {
                        let mut lp = [0.0; MAX_TAPS];
                        build_windowed_lowpass(
                            &mut lp,
                            config.taps,
                            cutoff_hz / config.sample_rate_hz,
                            config.window,
                        )?;
                        normalize_dc_slice(&mut lp[..config.taps])?;
                        let delta = db_to_linear(gain_db) - 1.0;
                        let mut i = 0usize;
                        while i < config.taps {
                            combined[i] += delta * lp[i];
                            i += 1;
                        }
                    }
                }
                EqBandShape::HighShelf { cutoff_hz, gain_db } => {
                    validate_cutoff(cutoff_hz, nyquist)?;
                    validate_gain_db(gain_db)?;
                    if band.enabled && gain_db.abs() > GAIN_EPSILON {
                        let mut hp = [0.0; MAX_TAPS];
                        build_windowed_lowpass(
                            &mut hp,
                            config.taps,
                            cutoff_hz / config.sample_rate_hz,
                            config.window,
                        )?;
                        normalize_dc_slice(&mut hp[..config.taps])?;
                        spectral_invert_slice(&mut hp[..config.taps]);
                        let delta = db_to_linear(gain_db) - 1.0;
                        let mut i = 0usize;
                        while i < config.taps {
                            combined[i] += delta * hp[i];
                            i += 1;
                        }
                    }
                }
                EqBandShape::BandPeak {
                    low_cutoff_hz,
                    high_cutoff_hz,
                    gain_db,
                } => {
                    validate_band_cutoffs(low_cutoff_hz, high_cutoff_hz, nyquist)?;
                    validate_gain_db(gain_db)?;
                    if band.enabled && gain_db.abs() > GAIN_EPSILON {
                        let mut low_lp = [0.0; MAX_TAPS];
                        let mut high_lp = [0.0; MAX_TAPS];
                        build_windowed_lowpass(
                            &mut low_lp,
                            config.taps,
                            low_cutoff_hz / config.sample_rate_hz,
                            config.window,
                        )?;
                        build_windowed_lowpass(
                            &mut high_lp,
                            config.taps,
                            high_cutoff_hz / config.sample_rate_hz,
                            config.window,
                        )?;
                        normalize_dc_slice(&mut low_lp[..config.taps])?;
                        normalize_dc_slice(&mut high_lp[..config.taps])?;
                        let delta = db_to_linear(gain_db) - 1.0;
                        let mut i = 0usize;
                        while i < config.taps {
                            combined[i] += delta * (high_lp[i] - low_lp[i]);
                            i += 1;
                        }
                    }
                }
                EqBandShape::LowCut { cutoff_hz } => {
                    validate_cutoff(cutoff_hz, nyquist)?;
                    if band.enabled {
                        let mut lp = [0.0; MAX_TAPS];
                        build_windowed_lowpass(
                            &mut lp,
                            config.taps,
                            cutoff_hz / config.sample_rate_hz,
                            config.window,
                        )?;
                        normalize_dc_slice(&mut lp[..config.taps])?;
                        let mut i = 0usize;
                        while i < config.taps {
                            combined[i] -= lp[i];
                            i += 1;
                        }
                    }
                }
                EqBandShape::HighCut { cutoff_hz } => {
                    validate_cutoff(cutoff_hz, nyquist)?;
                    if band.enabled {
                        let mut hp = [0.0; MAX_TAPS];
                        build_windowed_lowpass(
                            &mut hp,
                            config.taps,
                            cutoff_hz / config.sample_rate_hz,
                            config.window,
                        )?;
                        normalize_dc_slice(&mut hp[..config.taps])?;
                        spectral_invert_slice(&mut hp[..config.taps]);
                        let mut i = 0usize;
                        while i < config.taps {
                            combined[i] -= hp[i];
                            i += 1;
                        }
                    }
                }
            }
            band_idx += 1;
        }

        if config.normalize_dc {
            normalize_dc_slice(&mut combined[..config.taps])?;
        }

        let linear_gain = db_to_linear(config.output_gain_db);
        if (linear_gain - 1.0).abs() > 0.0 {
            let mut i = 0usize;
            while i < config.taps {
                combined[i] *= linear_gain;
                i += 1;
            }
        }

        enforce_even_symmetry(&mut combined[..config.taps]);
        verify_finite_slice(&combined[..config.taps])?;

        Ok(Self {
            coeffs: combined,
            taps: config.taps,
            sample_rate_hz: config.sample_rate_hz,
        })
    }

    pub fn impulse_identity(sample_rate_hz: f64, taps: usize) -> Result<Self, FirEqError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_taps(taps)?;
        let mut coeffs = [0.0; MAX_TAPS];
        coeffs[(taps - 1) / 2] = 1.0;
        Ok(Self {
            coeffs,
            taps,
            sample_rate_hz,
        })
    }

    pub fn taps(&self) -> usize {
        self.taps
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn group_delay_samples(&self) -> usize {
        (self.taps - 1) / 2
    }

    pub fn group_delay_seconds(&self) -> f64 {
        self.group_delay_samples() as f64 / self.sample_rate_hz
    }

    pub fn group_delay_ms(&self) -> f64 {
        self.group_delay_seconds() * 1_000.0
    }

    pub fn coefficients(&self) -> &[f64] {
        &self.coeffs[..self.taps]
    }

    pub fn dc_gain(&self) -> f64 {
        let mut sum = 0.0;
        let mut i = 0usize;
        while i < self.taps {
            sum += self.coeffs[i];
            i += 1;
        }
        sum
    }

    pub fn nyquist_gain(&self) -> f64 {
        let mut sum = 0.0;
        let mut i = 0usize;
        while i < self.taps {
            if i % 2 == 0 {
                sum += self.coeffs[i];
            } else {
                sum -= self.coeffs[i];
            }
            i += 1;
        }
        sum
    }

    pub fn l1_norm(&self) -> f64 {
        let mut sum = 0.0;
        let mut i = 0usize;
        while i < self.taps {
            sum += self.coeffs[i].abs();
            i += 1;
        }
        sum
    }

    pub fn symmetry_max_error(&self) -> f64 {
        let half = self.taps / 2;
        let mut max_err = 0.0;
        let mut i = 0usize;
        while i < half {
            let err = (self.coeffs[i] - self.coeffs[self.taps - 1 - i]).abs();
            if err > max_err {
                max_err = err;
            }
            i += 1;
        }
        max_err
    }

    pub fn spectral_invert(&mut self) {
        spectral_invert_slice(&mut self.coeffs[..self.taps]);
        enforce_even_symmetry(&mut self.coeffs[..self.taps]);
    }

    pub fn normalize_dc_gain(&mut self) -> Result<f64, FirEqError> {
        let scale = normalize_dc_slice(&mut self.coeffs[..self.taps])?;
        enforce_even_symmetry(&mut self.coeffs[..self.taps]);
        verify_finite_slice(&self.coeffs[..self.taps])?;
        Ok(scale)
    }

    pub fn frequency_response(&self, freq_hz: f64) -> Result<FrequencyResponsePoint, FirEqError> {
        let nyquist = self.sample_rate_hz * 0.5;
        if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > nyquist {
            return Err(FirEqError::InvalidQueryFrequency {
                freq_hz,
                nyquist_hz: nyquist,
            });
        }
        let omega = TAU * freq_hz / self.sample_rate_hz;
        let (real, imag) = evaluate_dtft_slice(&self.coeffs[..self.taps], omega);
        let magnitude = sqrt_f64(real * real + imag * imag);
        let magnitude_db = if magnitude <= 1.0e-12 {
            MIN_DB_FLOOR
        } else {
            20.0 * log10_f64(magnitude)
        };
        let phase_rad = atan2_f64(imag, real);
        Ok(FrequencyResponsePoint {
            freq_hz,
            real,
            imag,
            magnitude,
            magnitude_db,
            phase_rad,
            group_delay_samples: self.group_delay_samples() as f64,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupDelayCompensator {
    ring: [f64; MAX_GROUP_DELAY + 1],
    delay_samples: usize,
    write_pos: usize,
}

impl GroupDelayCompensator {
    pub fn new(delay_samples: usize) -> Result<Self, FirEqError> {
        if delay_samples > MAX_GROUP_DELAY {
            return Err(FirEqError::InvalidGroupDelay { delay_samples });
        }
        Ok(Self {
            ring: [0.0; MAX_GROUP_DELAY + 1],
            delay_samples,
            write_pos: 0,
        })
    }

    pub fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    pub fn reset(&mut self) {
        self.ring = [0.0; MAX_GROUP_DELAY + 1];
        self.write_pos = 0;
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let clean = sanitize_sample(input);
        if self.delay_samples == 0 {
            return clean;
        }
        let len = self.delay_samples;
        let delayed = self.ring[self.write_pos];
        self.ring[self.write_pos] = clean;
        self.write_pos += 1;
        if self.write_pos >= len {
            self.write_pos = 0;
        }
        sanitize_sample(delayed)
    }

    pub fn process_block(&mut self, input: &[f64], output: &mut [f64]) -> Result<(), FirEqError> {
        if input.len() != output.len() {
            return Err(FirEqError::BufferLengthMismatch {
                expected: input.len(),
                actual: output.len(),
            });
        }
        let mut i = 0usize;
        while i < input.len() {
            output[i] = self.process_sample(input[i]);
            i += 1;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearPhaseFirConvolver {
    kernel: FirKernel,
    ring: [f64; MAX_TAPS],
    write_pos: usize,
    dry_delay: GroupDelayCompensator,
}

impl LinearPhaseFirConvolver {
    pub fn new(kernel: FirKernel) -> Self {
        let delay = kernel.group_delay_samples();
        let dry_delay = GroupDelayCompensator {
            ring: [0.0; MAX_GROUP_DELAY + 1],
            delay_samples: delay,
            write_pos: 0,
        };
        Self {
            kernel,
            ring: [0.0; MAX_TAPS],
            write_pos: 0,
            dry_delay,
        }
    }

    pub fn from_config(config: FirKernelConfig) -> Result<Self, FirEqError> {
        let kernel = FirKernel::design(config)?;
        Ok(Self::new(kernel))
    }

    pub fn kernel(&self) -> &FirKernel {
        &self.kernel
    }

    pub fn group_delay_samples(&self) -> usize {
        self.kernel.group_delay_samples()
    }

    pub fn update_kernel(&mut self, kernel: FirKernel, reset_state: bool) {
        let delay_changed = self.kernel.taps != kernel.taps;
        self.kernel = kernel;
        if reset_state || delay_changed {
            self.dry_delay = GroupDelayCompensator {
                ring: [0.0; MAX_GROUP_DELAY + 1],
                delay_samples: self.kernel.group_delay_samples(),
                write_pos: 0,
            };
            self.reset();
        }
    }

    pub fn reset(&mut self) {
        self.ring = [0.0; MAX_TAPS];
        self.write_pos = 0;
        self.dry_delay.reset();
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let clean = sanitize_sample(input);
        let taps = self.kernel.taps;
        self.ring[self.write_pos] = clean;

        let mut acc = 0.0;
        let mut idx = self.write_pos;
        let mut k = 0usize;
        while k < taps {
            acc += self.kernel.coeffs[k] * self.ring[idx];
            if idx == 0 {
                idx = taps - 1;
            } else {
                idx -= 1;
            }
            k += 1;
        }

        self.write_pos += 1;
        if self.write_pos >= taps {
            self.write_pos = 0;
        }
        sanitize_sample(acc)
    }

    pub fn process_sample_dry_wet(&mut self, input: f64, wet_mix: f64) -> Result<f64, FirEqError> {
        validate_wet_mix(wet_mix)?;
        let clean = sanitize_sample(input);
        let wet = self.process_sample(clean);
        let dry = self.dry_delay.process_sample(clean);
        Ok(sanitize_sample(dry * (1.0 - wet_mix) + wet * wet_mix))
    }

    pub fn process_block(&mut self, input: &[f64], output: &mut [f64]) -> Result<(), FirEqError> {
        if input.len() != output.len() {
            return Err(FirEqError::BufferLengthMismatch {
                expected: input.len(),
                actual: output.len(),
            });
        }
        let mut i = 0usize;
        while i < input.len() {
            output[i] = self.process_sample(input[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f64]) {
        let mut i = 0usize;
        while i < buffer.len() {
            buffer[i] = self.process_sample(buffer[i]);
            i += 1;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoLinearPhaseFirEq {
    left: LinearPhaseFirConvolver,
    right: LinearPhaseFirConvolver,
    wet_mix: f64,
    bypassed: bool,
}

impl StereoLinearPhaseFirEq {
    pub fn new(kernel: FirKernel) -> Self {
        Self {
            left: LinearPhaseFirConvolver::new(kernel),
            right: LinearPhaseFirConvolver::new(kernel),
            wet_mix: 1.0,
            bypassed: false,
        }
    }

    pub fn from_config(config: FirKernelConfig) -> Result<Self, FirEqError> {
        let kernel = FirKernel::design(config)?;
        Ok(Self::new(kernel))
    }

    pub fn from_multi_band_config(config: &LinearPhaseFirEqConfig) -> Result<Self, FirEqError> {
        let kernel = FirKernel::design_multi_band_eq(config)?;
        Ok(Self::new(kernel))
    }

    pub fn kernel(&self) -> &FirKernel {
        self.left.kernel()
    }

    pub fn group_delay_samples(&self) -> usize {
        self.left.group_delay_samples()
    }

    pub fn set_bypass(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn set_wet_mix(&mut self, wet_mix: f64) -> Result<(), FirEqError> {
        validate_wet_mix(wet_mix)?;
        self.wet_mix = wet_mix;
        Ok(())
    }

    pub fn wet_mix(&self) -> f64 {
        self.wet_mix
    }

    pub fn update_kernel(&mut self, kernel: FirKernel, reset_state: bool) {
        self.left.update_kernel(kernel, reset_state);
        self.right.update_kernel(kernel, reset_state);
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_stereo_sample(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        let clean_l = sanitize_sample(left_in);
        let clean_r = sanitize_sample(right_in);
        let wet_l = self.left.process_sample(clean_l);
        let wet_r = self.right.process_sample(clean_r);
        let dry_l = self.left.dry_delay.process_sample(clean_l);
        let dry_r = self.right.dry_delay.process_sample(clean_r);
        if self.bypassed {
            (dry_l, dry_r)
        } else {
            let mix = self.wet_mix;
            let dry_gain = 1.0 - mix;
            (
                sanitize_sample(dry_l * dry_gain + wet_l * mix),
                sanitize_sample(dry_r * dry_gain + wet_r * mix),
            )
        }
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(), FirEqError> {
        let len = left_in.len();
        if right_in.len() != len {
            return Err(FirEqError::BufferLengthMismatch {
                expected: len,
                actual: right_in.len(),
            });
        }
        if left_out.len() != len {
            return Err(FirEqError::BufferLengthMismatch {
                expected: len,
                actual: left_out.len(),
            });
        }
        if right_out.len() != len {
            return Err(FirEqError::BufferLengthMismatch {
                expected: len,
                actual: right_out.len(),
            });
        }
        let mut i = 0usize;
        while i < len {
            let (l, r) = self.process_stereo_sample(left_in[i], right_in[i]);
            left_out[i] = l;
            right_out[i] = r;
            i += 1;
        }
        Ok(())
    }
}

pub fn compute_group_delay_samples(taps: usize) -> Result<usize, FirEqError> {
    validate_taps(taps)?;
    Ok((taps - 1) / 2)
}

pub fn kaiser_beta_from_stopband_db(stopband_attenuation_db: f64) -> Result<f64, FirEqError> {
    if !stopband_attenuation_db.is_finite()
        || stopband_attenuation_db < MIN_STOPBAND_ATTENUATION_DB
        || stopband_attenuation_db > MAX_STOPBAND_ATTENUATION_DB
    {
        return Err(FirEqError::InvalidStopbandAttenuation {
            attenuation_db: stopband_attenuation_db,
        });
    }
    let beta = if stopband_attenuation_db > 50.0 {
        0.1102 * (stopband_attenuation_db - 8.7)
    } else if stopband_attenuation_db >= 21.0 {
        let diff = stopband_attenuation_db - 21.0;
        0.5842 * pow_f64(diff, 0.4) + 0.078_86 * diff
    } else {
        0.0
    };
    if beta > MAX_KAISER_BETA {
        Ok(MAX_KAISER_BETA)
    } else {
        Ok(beta)
    }
}

pub fn estimate_kaiser_taps(
    transition_width_hz: f64,
    sample_rate_hz: f64,
    stopband_attenuation_db: f64,
) -> Result<usize, FirEqError> {
    validate_sample_rate(sample_rate_hz)?;
    let _ = kaiser_beta_from_stopband_db(stopband_attenuation_db)?;
    let nyquist = sample_rate_hz * 0.5;
    if !transition_width_hz.is_finite()
        || transition_width_hz <= 0.0
        || transition_width_hz >= nyquist
    {
        return Err(FirEqError::InvalidTransitionWidth {
            transition_width_hz,
            nyquist_hz: nyquist,
        });
    }
    let delta_omega = TAU * transition_width_hz / sample_rate_hz;
    let raw_order = if stopband_attenuation_db > 8.0 {
        (stopband_attenuation_db - 8.0) / (2.285 * delta_omega)
    } else {
        2.0
    };
    let mut order = ceil_positive_usize(raw_order);
    if order < 2 {
        order = 2;
    }
    let mut taps = order + 1;
    if taps % 2 == 0 {
        taps += 1;
    }
    if taps < MIN_TAPS {
        taps = MIN_TAPS;
    }
    if taps > MAX_TAPS {
        taps = MAX_TAPS;
    }
    Ok(taps)
}

pub fn evaluate_window_value(
    window: WindowFunction,
    index: usize,
    taps: usize,
) -> Result<f64, FirEqError> {
    validate_taps(taps)?;
    validate_window(window)?;
    if index >= taps {
        return Err(FirEqError::InvalidTapCount { taps });
    }
    Ok(window_sample_unchecked(window, index, taps))
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), FirEqError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(FirEqError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_taps(taps: usize) -> Result<(), FirEqError> {
    if taps < MIN_TAPS || taps > MAX_TAPS || taps % 2 == 0 {
        return Err(FirEqError::InvalidTapCount { taps });
    }
    Ok(())
}

fn validate_cutoff(cutoff_hz: f64, nyquist_hz: f64) -> Result<(), FirEqError> {
    if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= nyquist_hz {
        return Err(FirEqError::InvalidCutoffFrequency {
            cutoff_hz,
            nyquist_hz,
        });
    }
    Ok(())
}

fn validate_band_cutoffs(
    low_cutoff_hz: f64,
    high_cutoff_hz: f64,
    nyquist_hz: f64,
) -> Result<(), FirEqError> {
    validate_cutoff(low_cutoff_hz, nyquist_hz)?;
    validate_cutoff(high_cutoff_hz, nyquist_hz)?;
    if low_cutoff_hz >= high_cutoff_hz {
        return Err(FirEqError::InvalidBandRange {
            low_cutoff_hz,
            high_cutoff_hz,
        });
    }
    Ok(())
}

fn validate_window(window: WindowFunction) -> Result<(), FirEqError> {
    if let WindowFunction::Kaiser { beta } = window
        && (!beta.is_finite() || beta < 0.0 || beta > MAX_KAISER_BETA)
    {
        return Err(FirEqError::InvalidKaiserBeta { beta });
    }
    Ok(())
}

fn validate_gain_db(gain_db: f64) -> Result<(), FirEqError> {
    if !gain_db.is_finite() || gain_db < MIN_GAIN_DB || gain_db > MAX_GAIN_DB {
        return Err(FirEqError::InvalidGainDb { gain_db });
    }
    Ok(())
}

fn validate_wet_mix(wet_mix: f64) -> Result<(), FirEqError> {
    if !wet_mix.is_finite() || !(0.0..=1.0).contains(&wet_mix) {
        return Err(FirEqError::InvalidWetMix { wet_mix });
    }
    Ok(())
}

fn build_windowed_lowpass(
    coeffs: &mut [f64; MAX_TAPS],
    taps: usize,
    normalized_cutoff: f64,
    window: WindowFunction,
) -> Result<(), FirEqError> {
    let center = (taps - 1) / 2;
    let two_fc = 2.0 * normalized_cutoff;
    let mut n = 0usize;
    while n <= center {
        let offset = (n as f64) - (center as f64);
        let ideal = two_fc * sinc_normalized(two_fc * offset);
        let w = window_sample_unchecked(window, n, taps);
        let val = ideal * w;
        coeffs[n] = val;
        coeffs[taps - 1 - n] = val;
        n += 1;
    }
    verify_finite_slice(&coeffs[..taps])
}

fn window_sample_unchecked(window: WindowFunction, index: usize, taps: usize) -> f64 {
    let denom = (taps - 1) as f64;
    let u = (index as f64) / denom;
    match window {
        WindowFunction::Hann => 0.5 - 0.5 * cos_f64(TAU * u),
        WindowFunction::Hamming => 0.54 - 0.46 * cos_f64(TAU * u),
        WindowFunction::BlackmanHarris => {
            0.358_75 - 0.488_29 * cos_f64(TAU * u) + 0.141_28 * cos_f64(2.0 * TAU * u)
                - 0.011_68 * cos_f64(3.0 * TAU * u)
        }
        WindowFunction::Kaiser { beta } => {
            if beta <= 0.0 {
                return 1.0;
            }
            let t = 2.0 * u - 1.0;
            let rad = 1.0 - t * t;
            let arg = if rad <= 0.0 {
                0.0
            } else {
                beta * sqrt_f64(rad)
            };
            bessel_i0_f64(arg) / bessel_i0_f64(beta)
        }
    }
}

fn spectral_invert_slice(coeffs: &mut [f64]) {
    let center = (coeffs.len() - 1) / 2;
    let mut i = 0usize;
    while i < coeffs.len() {
        coeffs[i] = -coeffs[i];
        i += 1;
    }
    coeffs[center] += 1.0;
}

fn enforce_even_symmetry(coeffs: &mut [f64]) {
    let len = coeffs.len();
    let half = len / 2;
    let mut i = 0usize;
    while i < half {
        let avg = 0.5 * (coeffs[i] + coeffs[len - 1 - i]);
        coeffs[i] = avg;
        coeffs[len - 1 - i] = avg;
        i += 1;
    }
}

fn normalize_dc_slice(coeffs: &mut [f64]) -> Result<f64, FirEqError> {
    let mut sum = 0.0;
    let mut i = 0usize;
    while i < coeffs.len() {
        sum += coeffs[i];
        i += 1;
    }
    if !sum.is_finite() || sum.abs() <= GAIN_EPSILON {
        return Err(FirEqError::ZeroReferenceGain);
    }
    let scale = 1.0 / sum;
    i = 0;
    while i < coeffs.len() {
        coeffs[i] *= scale;
        i += 1;
    }
    Ok(scale)
}

fn normalize_nyquist_slice(coeffs: &mut [f64]) -> Result<f64, FirEqError> {
    let mut sum = 0.0;
    let mut i = 0usize;
    while i < coeffs.len() {
        if i % 2 == 0 {
            sum += coeffs[i];
        } else {
            sum -= coeffs[i];
        }
        i += 1;
    }
    if !sum.is_finite() || sum.abs() <= GAIN_EPSILON {
        return Err(FirEqError::ZeroReferenceGain);
    }
    let scale = 1.0 / sum;
    i = 0;
    while i < coeffs.len() {
        coeffs[i] *= scale;
        i += 1;
    }
    Ok(scale)
}

fn normalize_at_frequency_slice(
    coeffs: &mut [f64],
    freq_hz: f64,
    sample_rate_hz: f64,
) -> Result<f64, FirEqError> {
    let omega = TAU * freq_hz / sample_rate_hz;
    let (re, im) = evaluate_dtft_slice(coeffs, omega);
    let mag = sqrt_f64(re * re + im * im);
    if !mag.is_finite() || mag <= GAIN_EPSILON {
        return Err(FirEqError::ZeroReferenceGain);
    }
    let scale = 1.0 / mag;
    let mut i = 0usize;
    while i < coeffs.len() {
        coeffs[i] *= scale;
        i += 1;
    }
    Ok(scale)
}

fn evaluate_dtft_slice(coeffs: &[f64], omega: f64) -> (f64, f64) {
    let mut re = 0.0;
    let mut im = 0.0;
    let mut n = 0usize;
    while n < coeffs.len() {
        let angle = omega * (n as f64);
        re += coeffs[n] * cos_f64(angle);
        im -= coeffs[n] * sin_f64(angle);
        n += 1;
    }
    (re, im)
}

fn verify_finite_slice(coeffs: &[f64]) -> Result<(), FirEqError> {
    let mut i = 0usize;
    while i < coeffs.len() {
        if !coeffs[i].is_finite() {
            return Err(FirEqError::NonFiniteCoefficient);
        }
        i += 1;
    }
    Ok(())
}

fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

fn sinc_normalized(x: f64) -> f64 {
    if x.abs() < 1.0e-12 {
        1.0
    } else {
        let px = PI * x;
        sin_f64(px) / px
    }
}

fn sin_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    let mut r = x % TAU;
    if r > PI {
        r -= TAU;
    } else if r < -PI {
        r += TAU;
    }
    let reduced = if r > FRAC_PI_2 {
        PI - r
    } else if r < -FRAC_PI_2 {
        -PI - r
    } else {
        r
    };
    let x2 = reduced * reduced;
    let mut term = reduced;
    let mut sum = reduced;
    let mut k = 1usize;
    while k <= 12 {
        let d1 = (2 * k) as f64;
        let d2 = (2 * k + 1) as f64;
        term = -term * x2 / (d1 * d2);
        sum += term;
        k += 1;
    }
    sum
}

fn cos_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    let mut r = x % TAU;
    if r > PI {
        r -= TAU;
    } else if r < -PI {
        r += TAU;
    }
    let a = r.abs();
    let (sign, reduced) = if a > FRAC_PI_2 {
        (-1.0, PI - a)
    } else {
        (1.0, a)
    };
    let x2 = reduced * reduced;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1usize;
    while k <= 12 {
        let d1 = (2 * k - 1) as f64;
        let d2 = (2 * k) as f64;
        term = -term * x2 / (d1 * d2);
        sum += term;
        k += 1;
    }
    sign * sum
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1);
    let mut y = f64::from_bits(guess_bits);
    let mut iter = 0usize;
    while iter < 8 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        if x.is_sign_positive() {
            return f64::INFINITY;
        }
        if x.is_sign_negative() {
            return 0.0;
        }
        return f64::NAN;
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -745.0 {
        return 0.0;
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
    let mut n = 1usize;
    while n <= 20 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    scale_by_pow2(sum, k)
}

fn scale_by_pow2(value: f64, exp: i64) -> f64 {
    if exp >= -1022 && exp <= 1023 {
        let pow2 = f64::from_bits(((exp + 1023) as u64) << 52);
        return value * pow2;
    }
    let mut result = value;
    let mut rem = exp;
    while rem > 1023 {
        result *= f64::from_bits((2046_u64) << 52);
        rem -= 1023;
    }
    while rem < -1022 {
        result *= f64::from_bits(1_u64 << 52);
        rem += 1022;
    }
    let pow2 = f64::from_bits(((rem + 1023) as u64) << 52);
    result * pow2
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NAN;
    }
    let bits = x.to_bits();
    let mut exponent = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mantissa_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mantissa_bits);
    if m > SQRT_2 {
        m *= 0.5;
        exponent += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = 0.0;
    let mut k = 0usize;
    while k < 16 {
        sum += power / ((2 * k + 1) as f64);
        power *= t2;
        k += 1;
    }
    2.0 * sum + (exponent as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn pow_f64(base: f64, exponent: f64) -> f64 {
    if base <= 0.0 {
        if base == 0.0 && exponent > 0.0 {
            return 0.0;
        }
        return f64::NAN;
    }
    exp_f64(exponent * ln_f64(base))
}

fn atan_f64(z: f64) -> f64 {
    if !z.is_finite() {
        if z.is_sign_positive() {
            return FRAC_PI_2;
        }
        if z.is_sign_negative() {
            return -FRAC_PI_2;
        }
        return f64::NAN;
    }
    let sign = if z < 0.0 { -1.0 } else { 1.0 };
    let a = z.abs();
    let (offset, u) = if a > 2.414_213_562_373_095 {
        (FRAC_PI_2, -1.0 / a)
    } else if a > TAN_FRAC_PI_8 {
        (FRAC_PI_4, (a - 1.0) / (a + 1.0))
    } else {
        (0.0, a)
    };
    let u2 = u * u;
    let mut power = u;
    let mut sum = 0.0;
    let mut k = 0usize;
    while k < 22 {
        let term = power / ((2 * k + 1) as f64);
        if k % 2 == 0 {
            sum += term;
        } else {
            sum -= term;
        }
        power *= u2;
        k += 1;
    }
    sign * (offset + sum)
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if !x.is_finite() || !y.is_finite() {
        return f64::NAN;
    }
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            atan_f64(y / x) + PI
        } else {
            atan_f64(y / x) - PI
        }
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

fn bessel_i0_f64(x: f64) -> f64 {
    let half_x_sq = 0.25 * x * x;
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut k = 1usize;
    while k <= 80 {
        let kf = k as f64;
        term *= half_x_sq / (kf * kf);
        sum += term;
        if term <= sum * 1.0e-16 {
            break;
        }
        k += 1;
    }
    sum
}

fn ceil_positive_usize(value: f64) -> usize {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    if value >= (MAX_TAPS as f64) {
        return MAX_TAPS;
    }
    let truncated = value as usize;
    if (truncated as f64) < value {
        truncated + 1
    } else {
        truncated
    }
}

#[cfg(test)]
mod tests;
