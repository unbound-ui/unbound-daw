pub const MAX_MASK_FFT_SIZE: usize = 4096;
pub const MIN_MASK_FFT_SIZE: usize = 64;
pub const MIN_MEDIAN_WINDOW: usize = 3;
pub const MAX_MEDIAN_WINDOW: usize = 31;
pub const SAFETY_CEILING_LINEAR: f32 = 1.0;
pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1.0e-20;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const MIN_MASK_EXPONENT: f32 = 0.5;
pub const MAX_MASK_EXPONENT: f32 = 6.0;
pub const MIN_RESIDUAL_FLOOR_LINEAR: f32 = 1.0e-5;
pub const MAX_RESIDUAL_FLOOR_LINEAR: f32 = 0.5;
pub const DEFAULT_BINARY_THRESHOLD: f32 = 0.5;
pub const MAX_BAND_MASK_RULES: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SeparationMode {
    HpssOnly,
    MidSideOnly,
    HpssAndMidSide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MaskCurveKind {
    WienerPower,
    SoftRatio,
    BinaryClamp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandMaskRule {
    pub low_hz: f32,
    pub high_hz: f32,
    pub harmonic_gain: f32,
    pub percussive_gain: f32,
    pub mid_gain: f32,
    pub side_gain: f32,
    pub enabled: bool,
}

impl Default for BandMaskRule {
    fn default() -> Self {
        Self {
            low_hz: 20.0,
            high_hz: 20_000.0,
            harmonic_gain: 1.0,
            percussive_gain: 1.0,
            mid_gain: 1.0,
            side_gain: 1.0,
            enabled: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpectralMaskConfig {
    pub sample_rate_hz: f32,
    pub fft_size: usize,
    pub hop_size: usize,
    pub mode: SeparationMode,
    pub mask_curve: MaskCurveKind,
    pub harmonic_median_frames: usize,
    pub percussive_median_bins: usize,
    pub mask_exponent: f32,
    pub residual_floor_linear: f32,
    pub binary_threshold: f32,
    pub crossfade_samples: usize,
    pub wet_mix: f32,
    pub band_rule_count: usize,
    pub band_rules: [BandMaskRule; MAX_BAND_MASK_RULES],
}

impl Default for SpectralMaskConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            fft_size: 256,
            hop_size: 64,
            mode: SeparationMode::HpssAndMidSide,
            mask_curve: MaskCurveKind::WienerPower,
            harmonic_median_frames: 5,
            percussive_median_bins: 5,
            mask_exponent: 2.0,
            residual_floor_linear: 0.001,
            binary_threshold: DEFAULT_BINARY_THRESHOLD,
            crossfade_samples: 16,
            wet_mix: 1.0,
            band_rule_count: 0,
            band_rules: [BandMaskRule::default(); MAX_BAND_MASK_RULES],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StemFrameSample {
    pub harmonic_mid: f32,
    pub harmonic_side: f32,
    pub percussive_mid: f32,
    pub percussive_side: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MaskEnergyMetrics {
    pub harmonic_mid_rms: f32,
    pub harmonic_side_rms: f32,
    pub percussive_mid_rms: f32,
    pub percussive_side_rms: f32,
    pub input_rms: f32,
    pub output_rms: f32,
    pub peak_output_abs: f32,
    pub sanitized_sample_count: u64,
    pub clamped_sample_count: u64,
    pub frames_processed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpectralMaskError {
    InvalidSampleRate,
    UnsupportedFftSize(usize),
    InvalidHopSize(usize),
    InvalidMedianWindow,
    InvalidMaskExponent,
    InvalidResidualFloor,
    InvalidBinaryThreshold,
    InvalidWetMix,
    InvalidBandRuleCount(usize),
    InvalidBandRule(usize),
    BufferLengthMismatch,
    MaskLengthMismatch,
}

pub fn validate_config(config: &SpectralMaskConfig) -> Result<(), SpectralMaskError> {
    if !config.sample_rate_hz.is_finite()
        || config.sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(SpectralMaskError::InvalidSampleRate);
    }

    if config.fft_size < MIN_MASK_FFT_SIZE
        || config.fft_size > MAX_MASK_FFT_SIZE
        || !config.fft_size.is_power_of_two()
    {
        return Err(SpectralMaskError::UnsupportedFftSize(config.fft_size));
    }

    let min_hop = config.fft_size / 8;
    let max_hop = config.fft_size / 2;
    if !config.hop_size.is_power_of_two() || config.hop_size < min_hop || config.hop_size > max_hop
    {
        return Err(SpectralMaskError::InvalidHopSize(config.hop_size));
    }

    if !is_valid_median_window(config.harmonic_median_frames)
        || !is_valid_median_window(config.percussive_median_bins)
    {
        return Err(SpectralMaskError::InvalidMedianWindow);
    }

    if !config.mask_exponent.is_finite()
        || config.mask_exponent < MIN_MASK_EXPONENT
        || config.mask_exponent > MAX_MASK_EXPONENT
    {
        return Err(SpectralMaskError::InvalidMaskExponent);
    }

    if !config.residual_floor_linear.is_finite()
        || config.residual_floor_linear < MIN_RESIDUAL_FLOOR_LINEAR
        || config.residual_floor_linear > MAX_RESIDUAL_FLOOR_LINEAR
    {
        return Err(SpectralMaskError::InvalidResidualFloor);
    }

    if !config.binary_threshold.is_finite()
        || config.binary_threshold <= 0.0
        || config.binary_threshold >= 1.0
    {
        return Err(SpectralMaskError::InvalidBinaryThreshold);
    }

    if !config.wet_mix.is_finite() || config.wet_mix < 0.0 || config.wet_mix > 1.0 {
        return Err(SpectralMaskError::InvalidWetMix);
    }

    if config.band_rule_count > MAX_BAND_MASK_RULES {
        return Err(SpectralMaskError::InvalidBandRuleCount(
            config.band_rule_count,
        ));
    }

    let nyquist = config.sample_rate_hz * 0.5;
    let mut index = 0;
    while index < config.band_rule_count {
        let rule = config.band_rules[index];
        if !rule.low_hz.is_finite()
            || !rule.high_hz.is_finite()
            || rule.low_hz < 0.0
            || rule.low_hz >= rule.high_hz
            || rule.high_hz > nyquist
            || !is_valid_gain(rule.harmonic_gain)
            || !is_valid_gain(rule.percussive_gain)
            || !is_valid_gain(rule.mid_gain)
            || !is_valid_gain(rule.side_gain)
        {
            return Err(SpectralMaskError::InvalidBandRule(index));
        }
        index += 1;
    }

    Ok(())
}

fn is_valid_median_window(size: usize) -> bool {
    size >= MIN_MEDIAN_WINDOW && size <= MAX_MEDIAN_WINDOW && size % 2 == 1
}

fn is_valid_gain(gain: f32) -> bool {
    gain.is_finite() && (0.0..=4.0).contains(&gain)
}
