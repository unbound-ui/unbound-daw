use super::types::{
    VocoderBandStripConfig, VocoderCarrierConfig, VocoderEngineState, VocoderModelError,
    VocoderStudioState,
};
use super::{VOCODER_MAX_BANDS, VOCODER_SCHEMA_VERSION};

const MIN_HZ_LOW: f32 = 40.0;
const MIN_HZ_HIGH: f32 = 400.0;
const MAX_HZ_LOW: f32 = 2000.0;
const MAX_HZ_HIGH: f32 = 18_000.0;
const MIN_HZ_RATIO: f32 = 4.0;

const ENV_ATTACK_MIN_MS: f32 = 0.5;
const ENV_ATTACK_MAX_MS: f32 = 200.0;
const ENV_RELEASE_MIN_MS: f32 = 5.0;
const ENV_RELEASE_MAX_MS: f32 = 1500.0;
const FORMANT_SHIFT_MIN_ST: f32 = -12.0;
const FORMANT_SHIFT_MAX_ST: f32 = 12.0;
const BANDWIDTH_SCALE_MIN: f32 = 0.25;
const BANDWIDTH_SCALE_MAX: f32 = 3.0;
const LPC_ORDER_MIN: u8 = 8;
const LPC_ORDER_MAX: u8 = 16;

const SIBILANCE_SENSITIVITY_MIN: f32 = 0.0;
const SIBILANCE_SENSITIVITY_MAX: f32 = 1.0;
const SIBILANCE_LEVEL_MIN_DB: f32 = -24.0;
const SIBILANCE_LEVEL_MAX_DB: f32 = 12.0;

const CARRIER_OCTAVE_MIN: i8 = -2;
const CARRIER_OCTAVE_MAX: i8 = 2;
const CARRIER_DETUNE_MIN_CENTS: f32 = 0.0;
const CARRIER_DETUNE_MAX_CENTS: f32 = 50.0;
const CARRIER_PULSE_WIDTH_MIN: f32 = 0.05;
const CARRIER_PULSE_WIDTH_MAX: f32 = 0.95;
const CARRIER_STEREO_SPREAD_MIN: f32 = 0.0;
const CARRIER_STEREO_SPREAD_MAX: f32 = 1.0;
const CARRIER_LEVEL_MIN_DB: f32 = -36.0;
const CARRIER_LEVEL_MAX_DB: f32 = 6.0;

const BAND_GAIN_MIN_DB: f32 = -36.0;
const BAND_GAIN_MAX_DB: f32 = 18.0;
const BAND_PAN_MIN: f32 = -1.0;
const BAND_PAN_MAX: f32 = 1.0;

const DRY_WET_MIN: f32 = 0.0;
const DRY_WET_MAX: f32 = 1.0;
const OUTPUT_TRIM_MIN_DB: f32 = -24.0;
const OUTPUT_TRIM_MAX_DB: f32 = 24.0;

fn sanitize_f32(value: f32, default: f32, min: f32, max: f32) -> f32 {
    let clamped = if value.is_finite() {
        value.clamp(min, max)
    } else {
        default.clamp(min, max)
    };
    if clamped == 0.0 { 0.0 } else { clamped }
}

fn validate_f32(value: f32, min: f32, max: f32) -> Result<(), VocoderModelError> {
    if !value.is_finite() || !(min..=max).contains(&value) {
        return Err(VocoderModelError::NonFiniteParameter);
    }
    Ok(())
}

impl VocoderBandStripConfig {
    pub fn sanitize(&mut self) {
        let defaults = Self::default();
        self.gain_db = sanitize_f32(
            self.gain_db,
            defaults.gain_db,
            BAND_GAIN_MIN_DB,
            BAND_GAIN_MAX_DB,
        );
        self.pan = sanitize_f32(self.pan, defaults.pan, BAND_PAN_MIN, BAND_PAN_MAX);
    }

    pub fn validate(&self) -> Result<(), VocoderModelError> {
        validate_f32(self.gain_db, BAND_GAIN_MIN_DB, BAND_GAIN_MAX_DB)?;
        validate_f32(self.pan, BAND_PAN_MIN, BAND_PAN_MAX)?;
        Ok(())
    }
}

impl VocoderCarrierConfig {
    pub fn sanitize(&mut self) {
        let defaults = Self::default();
        self.octave_shift = self
            .octave_shift
            .clamp(CARRIER_OCTAVE_MIN, CARRIER_OCTAVE_MAX);
        self.detune_cents = sanitize_f32(
            self.detune_cents,
            defaults.detune_cents,
            CARRIER_DETUNE_MIN_CENTS,
            CARRIER_DETUNE_MAX_CENTS,
        );
        self.pulse_width = sanitize_f32(
            self.pulse_width,
            defaults.pulse_width,
            CARRIER_PULSE_WIDTH_MIN,
            CARRIER_PULSE_WIDTH_MAX,
        );
        self.stereo_spread = sanitize_f32(
            self.stereo_spread,
            defaults.stereo_spread,
            CARRIER_STEREO_SPREAD_MIN,
            CARRIER_STEREO_SPREAD_MAX,
        );
        self.level_db = sanitize_f32(
            self.level_db,
            defaults.level_db,
            CARRIER_LEVEL_MIN_DB,
            CARRIER_LEVEL_MAX_DB,
        );
    }

    pub fn validate(&self) -> Result<(), VocoderModelError> {
        if !(CARRIER_OCTAVE_MIN..=CARRIER_OCTAVE_MAX).contains(&self.octave_shift) {
            return Err(VocoderModelError::NonFiniteParameter);
        }
        validate_f32(
            self.detune_cents,
            CARRIER_DETUNE_MIN_CENTS,
            CARRIER_DETUNE_MAX_CENTS,
        )?;
        validate_f32(
            self.pulse_width,
            CARRIER_PULSE_WIDTH_MIN,
            CARRIER_PULSE_WIDTH_MAX,
        )?;
        validate_f32(
            self.stereo_spread,
            CARRIER_STEREO_SPREAD_MIN,
            CARRIER_STEREO_SPREAD_MAX,
        )?;
        validate_f32(self.level_db, CARRIER_LEVEL_MIN_DB, CARRIER_LEVEL_MAX_DB)?;
        Ok(())
    }
}

impl VocoderEngineState {
    pub fn sanitize(&mut self) {
        let defaults = Self::default();
        self.min_hz = sanitize_f32(self.min_hz, defaults.min_hz, MIN_HZ_LOW, MIN_HZ_HIGH);
        self.max_hz = sanitize_f32(self.max_hz, defaults.max_hz, MAX_HZ_LOW, MAX_HZ_HIGH);
        if self.max_hz < self.min_hz * MIN_HZ_RATIO {
            self.max_hz = (self.min_hz * MIN_HZ_RATIO).clamp(MAX_HZ_LOW, MAX_HZ_HIGH);
        }
        self.env_attack_ms = sanitize_f32(
            self.env_attack_ms,
            defaults.env_attack_ms,
            ENV_ATTACK_MIN_MS,
            ENV_ATTACK_MAX_MS,
        );
        self.env_release_ms = sanitize_f32(
            self.env_release_ms,
            defaults.env_release_ms,
            ENV_RELEASE_MIN_MS,
            ENV_RELEASE_MAX_MS,
        );
        self.formant_shift_semitones = sanitize_f32(
            self.formant_shift_semitones,
            defaults.formant_shift_semitones,
            FORMANT_SHIFT_MIN_ST,
            FORMANT_SHIFT_MAX_ST,
        );
        self.bandwidth_scale = sanitize_f32(
            self.bandwidth_scale,
            defaults.bandwidth_scale,
            BANDWIDTH_SCALE_MIN,
            BANDWIDTH_SCALE_MAX,
        );
        self.lpc_order = self.lpc_order.clamp(LPC_ORDER_MIN, LPC_ORDER_MAX);
        self.sibilance_sensitivity = sanitize_f32(
            self.sibilance_sensitivity,
            defaults.sibilance_sensitivity,
            SIBILANCE_SENSITIVITY_MIN,
            SIBILANCE_SENSITIVITY_MAX,
        );
        self.sibilance_level_db = sanitize_f32(
            self.sibilance_level_db,
            defaults.sibilance_level_db,
            SIBILANCE_LEVEL_MIN_DB,
            SIBILANCE_LEVEL_MAX_DB,
        );
        self.carrier.sanitize();
        for band in &mut self.bands {
            band.sanitize();
        }
        self.dry_wet_mix = sanitize_f32(
            self.dry_wet_mix,
            defaults.dry_wet_mix,
            DRY_WET_MIN,
            DRY_WET_MAX,
        );
        self.output_trim_db = sanitize_f32(
            self.output_trim_db,
            defaults.output_trim_db,
            OUTPUT_TRIM_MIN_DB,
            OUTPUT_TRIM_MAX_DB,
        );
    }

    pub fn validate(&self) -> Result<(), VocoderModelError> {
        if !self.min_hz.is_finite() || !self.max_hz.is_finite() {
            return Err(VocoderModelError::NonFiniteParameter);
        }
        if !(MIN_HZ_LOW..=MIN_HZ_HIGH).contains(&self.min_hz)
            || !(MAX_HZ_LOW..=MAX_HZ_HIGH).contains(&self.max_hz)
            || self.max_hz < self.min_hz * MIN_HZ_RATIO
        {
            return Err(VocoderModelError::InvalidFrequencyBounds);
        }
        validate_f32(self.env_attack_ms, ENV_ATTACK_MIN_MS, ENV_ATTACK_MAX_MS)?;
        validate_f32(self.env_release_ms, ENV_RELEASE_MIN_MS, ENV_RELEASE_MAX_MS)?;
        validate_f32(
            self.formant_shift_semitones,
            FORMANT_SHIFT_MIN_ST,
            FORMANT_SHIFT_MAX_ST,
        )?;
        validate_f32(
            self.bandwidth_scale,
            BANDWIDTH_SCALE_MIN,
            BANDWIDTH_SCALE_MAX,
        )?;
        if !(LPC_ORDER_MIN..=LPC_ORDER_MAX).contains(&self.lpc_order) {
            return Err(VocoderModelError::NonFiniteParameter);
        }
        validate_f32(
            self.sibilance_sensitivity,
            SIBILANCE_SENSITIVITY_MIN,
            SIBILANCE_SENSITIVITY_MAX,
        )?;
        validate_f32(
            self.sibilance_level_db,
            SIBILANCE_LEVEL_MIN_DB,
            SIBILANCE_LEVEL_MAX_DB,
        )?;
        self.carrier.validate()?;
        for band in &self.bands {
            band.validate()?;
        }
        validate_f32(self.dry_wet_mix, DRY_WET_MIN, DRY_WET_MAX)?;
        validate_f32(self.output_trim_db, OUTPUT_TRIM_MIN_DB, OUTPUT_TRIM_MAX_DB)?;
        Ok(())
    }
}

impl VocoderStudioState {
    pub fn sanitize(&mut self) {
        self.slot_a.sanitize();
        self.slot_b.sanitize();
        let max_band = (VOCODER_MAX_BANDS - 1) as u8;
        if self.selected_band > max_band {
            self.selected_band = max_band;
        }
    }

    pub fn validate(&self) -> Result<(), VocoderModelError> {
        if self.schema_version != VOCODER_SCHEMA_VERSION {
            return Err(VocoderModelError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        if usize::from(self.selected_band) >= VOCODER_MAX_BANDS {
            return Err(VocoderModelError::NonFiniteParameter);
        }
        self.slot_a.validate()?;
        self.slot_b.validate()?;
        Ok(())
    }
}
