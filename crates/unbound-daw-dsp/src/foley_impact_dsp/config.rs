use super::error::FoleyDspError;

pub const FOLEY_DSP_LAYER_COUNT: usize = 4;
pub const MAX_PHASE_SHIFT_SAMPLES: usize = 512;
pub const LIMITER_LOOKAHEAD_MAX_SAMPLES: usize = 192;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const DENORMAL_ZERO_THRESHOLD: f64 = 1e-24;

#[inline]
pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_ZERO_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || (value as f64).abs() < DENORMAL_ZERO_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db * 0.05)
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 1e-12 {
        -120.0
    } else {
        20.0 * linear.log10()
    }
}

pub(crate) fn validate_range(
    param: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), FoleyDspError> {
    if !value.is_finite() {
        return Err(FoleyDspError::NonFiniteParam { param });
    }
    if value < min || value > max {
        return Err(FoleyDspError::InvalidParamRange {
            param,
            value,
            min,
            max,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultibandTransientConfig {
    pub enabled: bool,
    pub low_crossover_hz: f64,
    pub high_crossover_hz: f64,
    pub low_attack_db: f64,
    pub low_sustain_db: f64,
    pub mid_attack_db: f64,
    pub mid_sustain_db: f64,
    pub high_attack_db: f64,
    pub high_sustain_db: f64,
}

impl Default for MultibandTransientConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            low_crossover_hz: 200.0,
            high_crossover_hz: 2_800.0,
            low_attack_db: 0.0,
            low_sustain_db: 0.0,
            mid_attack_db: 0.0,
            mid_sustain_db: 0.0,
            high_attack_db: 0.0,
            high_sustain_db: 0.0,
        }
    }
}

impl MultibandTransientConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), FoleyDspError> {
        if !self.low_crossover_hz.is_finite() {
            return Err(FoleyDspError::NonFiniteParam {
                param: "low_crossover_hz",
            });
        }
        if !self.high_crossover_hz.is_finite() {
            return Err(FoleyDspError::NonFiniteParam {
                param: "high_crossover_hz",
            });
        }
        let max_xover = sample_rate_hz * 0.45;
        if self.low_crossover_hz < 20.0
            || self.high_crossover_hz <= self.low_crossover_hz
            || self.high_crossover_hz > max_xover
        {
            return Err(FoleyDspError::InvalidCrossover {
                low_hz: self.low_crossover_hz,
                high_hz: self.high_crossover_hz,
                sample_rate_hz,
            });
        }
        validate_range("low_attack_db", self.low_attack_db, -12.0, 12.0)?;
        validate_range("low_sustain_db", self.low_sustain_db, -12.0, 12.0)?;
        validate_range("mid_attack_db", self.mid_attack_db, -12.0, 12.0)?;
        validate_range("mid_sustain_db", self.mid_sustain_db, -12.0, 12.0)?;
        validate_range("high_attack_db", self.high_attack_db, -12.0, 12.0)?;
        validate_range("high_sustain_db", self.high_sustain_db, -12.0, 12.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubImpactSynthConfig {
    pub enabled: bool,
    pub start_freq_hz: f64,
    pub end_freq_hz: f64,
    pub pitch_decay_ms: f64,
    pub attack_ms: f64,
    pub amp_decay_ms: f64,
    pub harmonic_drive: f64,
    pub click_mix: f64,
    pub gain_db: f64,
}

impl Default for SubImpactSynthConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            start_freq_hz: 140.0,
            end_freq_hz: 40.0,
            pitch_decay_ms: 60.0,
            attack_ms: 2.0,
            amp_decay_ms: 350.0,
            harmonic_drive: 0.35,
            click_mix: 0.15,
            gain_db: -3.0,
        }
    }
}

impl SubImpactSynthConfig {
    pub fn validate(&self) -> Result<(), FoleyDspError> {
        validate_range("start_freq_hz", self.start_freq_hz, 20.0, 500.0)?;
        validate_range("end_freq_hz", self.end_freq_hz, 15.0, 300.0)?;
        validate_range("pitch_decay_ms", self.pitch_decay_ms, 10.0, 400.0)?;
        validate_range("attack_ms", self.attack_ms, 0.5, 20.0)?;
        validate_range("amp_decay_ms", self.amp_decay_ms, 40.0, 1_500.0)?;
        validate_range("harmonic_drive", self.harmonic_drive, 0.0, 1.0)?;
        validate_range("click_mix", self.click_mix, 0.0, 1.0)?;
        validate_range("gain_db", self.gain_db, -60.0, 12.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerPhaseConfig {
    pub delay_samples_frac: f64,
    pub polarity_invert: bool,
    pub gain_linear: f64,
    pub pan: f64,
}

impl Default for LayerPhaseConfig {
    fn default() -> Self {
        Self {
            delay_samples_frac: 0.0,
            polarity_invert: false,
            gain_linear: 1.0,
            pan: 0.0,
        }
    }
}

impl LayerPhaseConfig {
    pub fn validate(&self) -> Result<(), FoleyDspError> {
        validate_range(
            "delay_samples_frac",
            self.delay_samples_frac,
            0.0,
            MAX_PHASE_SHIFT_SAMPLES as f64,
        )?;
        validate_range("gain_linear", self.gain_linear, 0.0, 16.0)?;
        validate_range("pan", self.pan, -1.0, 1.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerToneConfig {
    pub hpf_enabled: bool,
    pub hpf_cutoff_hz: f64,
    pub lpf_enabled: bool,
    pub lpf_cutoff_hz: f64,
    pub pitch_semitones: f64,
}

impl Default for LayerToneConfig {
    fn default() -> Self {
        Self {
            hpf_enabled: false,
            hpf_cutoff_hz: 30.0,
            lpf_enabled: false,
            lpf_cutoff_hz: 18_000.0,
            pitch_semitones: 0.0,
        }
    }
}

impl LayerToneConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), FoleyDspError> {
        let max_cutoff = sample_rate_hz * 0.45;
        validate_range("hpf_cutoff_hz", self.hpf_cutoff_hz, 20.0, max_cutoff)?;
        validate_range("lpf_cutoff_hz", self.lpf_cutoff_hz, 20.0, max_cutoff)?;
        validate_range("pitch_semitones", self.pitch_semitones, -24.0, 24.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrickwallLimiterConfig {
    pub enabled: bool,
    pub ceiling_dbtp: f64,
    pub lookahead_ms: f64,
    pub release_ms: f64,
}

impl Default for BrickwallLimiterConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ceiling_dbtp: -1.0,
            lookahead_ms: 1.5,
            release_ms: 80.0,
        }
    }
}

impl BrickwallLimiterConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), FoleyDspError> {
        validate_range("ceiling_dbtp", self.ceiling_dbtp, -24.0, 0.0)?;
        let max_lookahead_ms = (LIMITER_LOOKAHEAD_MAX_SAMPLES as f64 / sample_rate_hz) * 1_000.0;
        validate_range(
            "lookahead_ms",
            self.lookahead_ms,
            0.1,
            max_lookahead_ms.max(0.1),
        )?;
        validate_range("release_ms", self.release_ms, 5.0, 1_000.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoleyImpactDspConfig {
    pub sample_rate_hz: f64,
    pub layers: [LayerPhaseConfig; FOLEY_DSP_LAYER_COUNT],
    pub transient: MultibandTransientConfig,
    pub sub_synth: SubImpactSynthConfig,
    pub limiter: BrickwallLimiterConfig,
}

impl Default for FoleyImpactDspConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            layers: [LayerPhaseConfig::default(); FOLEY_DSP_LAYER_COUNT],
            transient: MultibandTransientConfig::default(),
            sub_synth: SubImpactSynthConfig::default(),
            limiter: BrickwallLimiterConfig::default(),
        }
    }
}

impl FoleyImpactDspConfig {
    pub fn validate(&self) -> Result<(), FoleyDspError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(FoleyDspError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        for layer in &self.layers {
            layer.validate()?;
        }
        self.transient.validate(self.sample_rate_hz)?;
        self.sub_synth.validate()?;
        self.limiter.validate(self.sample_rate_hz)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseAlignEstimate {
    pub optimal_shift_samples: i32,
    pub invert_polarity: bool,
    pub peak_correlation: f64,
    pub energy_gain_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FoleyImpactTelemetry {
    pub layer_peak_linear: [f32; FOLEY_DSP_LAYER_COUNT],
    pub output_sample_peak_dbfs: f32,
    pub output_true_peak_dbtp: f32,
    pub limiter_gain_reduction_db: f32,
    pub sub_synth_active: bool,
}
