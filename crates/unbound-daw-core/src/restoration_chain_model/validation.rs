use std::collections::BTreeSet;

use crate::restoration_chain_model::error::RestorationChainModelError;
use crate::restoration_chain_model::types::{
    DeClickParams, DeClipParams, DeHumParams, DeNoiseParams, MAX_AR_ORDER, MAX_BATCH_PRESETS,
    MAX_CLICK_LEN_SAMPLES, MAX_HUM_HARMONICS, MIN_AR_ORDER, NOISE_PROFILE_BANDS,
    NoiseFingerprintMetadata, RESTORATION_CHAIN_SCHEMA_VERSION, RestorationBatchPreset,
    RestorationChainConfig, RestorationModuleOrder,
};

fn validate_f64_range(
    field: &str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), RestorationChainModelError> {
    if !value.is_finite() {
        return Err(RestorationChainModelError::NonFiniteFloat {
            field: field.to_string(),
            value,
        });
    }
    if value < min || value > max {
        return Err(RestorationChainModelError::OutOfRangeFloat {
            field: field.to_string(),
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn validate_usize_range(
    field: &str,
    value: usize,
    min: usize,
    max: usize,
) -> Result<(), RestorationChainModelError> {
    if value < min || value > max {
        return Err(RestorationChainModelError::OutOfRangeUsize {
            field: field.to_string(),
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn validate_preset_id(preset_id: &str) -> Result<(), RestorationChainModelError> {
    if preset_id.is_empty() || preset_id.len() > 64 {
        return Err(RestorationChainModelError::InvalidPresetId {
            preset_id: preset_id.to_string(),
        });
    }
    let is_valid = preset_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !is_valid {
        return Err(RestorationChainModelError::InvalidPresetId {
            preset_id: preset_id.to_string(),
        });
    }
    Ok(())
}

impl DeClickParams {
    pub fn validate(&self) -> Result<(), RestorationChainModelError> {
        validate_f64_range("de_click.sensitivity", self.sensitivity, 0.0, 1.0)?;
        validate_usize_range(
            "de_click.max_click_len_samples",
            self.max_click_len_samples,
            1,
            MAX_CLICK_LEN_SAMPLES,
        )?;
        validate_usize_range(
            "de_click.ar_order",
            self.ar_order,
            MIN_AR_ORDER,
            MAX_AR_ORDER,
        )?;
        validate_f64_range(
            "de_click.preserve_transients",
            self.preserve_transients,
            0.0,
            1.0,
        )?;
        Ok(())
    }
}

impl DeClipParams {
    pub fn validate(&self) -> Result<(), RestorationChainModelError> {
        validate_f64_range("de_clip.threshold_linear", self.threshold_linear, 0.1, 1.0)?;
        validate_f64_range(
            "de_clip.makeup_headroom_db",
            self.makeup_headroom_db,
            -12.0,
            0.0,
        )?;
        validate_f64_range("de_clip.ar_blend", self.ar_blend, 0.0, 1.0)?;
        Ok(())
    }
}

impl DeHumParams {
    pub fn validate(&self) -> Result<(), RestorationChainModelError> {
        validate_f64_range("de_hum.base_freq_hz", self.base_freq_hz, 45.0, 65.0)?;
        validate_usize_range(
            "de_hum.harmonic_count",
            self.harmonic_count,
            1,
            MAX_HUM_HARMONICS,
        )?;
        validate_f64_range("de_hum.notch_q", self.notch_q, 5.0, 80.0)?;
        validate_f64_range("de_hum.max_depth_db", self.max_depth_db, 0.0, 60.0)?;
        Ok(())
    }
}

impl DeNoiseParams {
    pub fn validate(&self) -> Result<(), RestorationChainModelError> {
        validate_f64_range("de_noise.reduction_db", self.reduction_db, 0.0, 48.0)?;
        validate_f64_range("de_noise.sensitivity_db", self.sensitivity_db, -24.0, 24.0)?;
        validate_f64_range("de_noise.dd_alpha", self.dd_alpha, 0.80, 0.995)?;
        validate_f64_range("de_noise.freq_smoothing", self.freq_smoothing, 0.0, 1.0)?;
        Ok(())
    }
}

impl NoiseFingerprintMetadata {
    pub fn validate(&self) -> Result<(), RestorationChainModelError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(RestorationChainModelError::InvalidFingerprintSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if self.band_floor_db.len() != NOISE_PROFILE_BANDS {
            return Err(RestorationChainModelError::InvalidFingerprintBandCount {
                expected: NOISE_PROFILE_BANDS,
                actual: self.band_floor_db.len(),
            });
        }
        for (idx, value) in self.band_floor_db.iter().copied().enumerate() {
            if !value.is_finite() {
                return Err(RestorationChainModelError::NonFiniteFloat {
                    field: format!("noise_fingerprint.band_floor_db[{idx}]"),
                    value,
                });
            }
            if !(-180.0..=24.0).contains(&value) {
                return Err(RestorationChainModelError::OutOfRangeFloat {
                    field: format!("noise_fingerprint.band_floor_db[{idx}]"),
                    value,
                    min: -180.0,
                    max: 24.0,
                });
            }
        }
        if self.profile_label_zh.trim().is_empty() {
            return Err(RestorationChainModelError::EmptyFingerprintLabel);
        }
        Ok(())
    }
}

impl RestorationBatchPreset {
    pub fn validate(&self) -> Result<(), RestorationChainModelError> {
        validate_preset_id(&self.preset_id)?;
        if self.name_zh.trim().is_empty() {
            return Err(RestorationChainModelError::EmptyPresetField {
                preset_id: self.preset_id.clone(),
                field: "name_zh".to_string(),
            });
        }
        if self.description_zh.trim().is_empty() {
            return Err(RestorationChainModelError::EmptyPresetField {
                preset_id: self.preset_id.clone(),
                field: "description_zh".to_string(),
            });
        }
        if self.category_zh.trim().is_empty() {
            return Err(RestorationChainModelError::EmptyPresetField {
                preset_id: self.preset_id.clone(),
                field: "category_zh".to_string(),
            });
        }
        self.de_click.validate()?;
        self.de_clip.validate()?;
        self.de_hum.validate()?;
        self.de_noise.validate()?;
        validate_f64_range("preset.dry_wet_mix", self.dry_wet_mix, 0.0, 1.0)?;
        validate_f64_range("preset.output_trim_db", self.output_trim_db, -24.0, 12.0)?;
        Ok(())
    }
}

impl RestorationChainConfig {
    pub fn validate(&self) -> Result<(), RestorationChainModelError> {
        if self.schema_version != RESTORATION_CHAIN_SCHEMA_VERSION {
            return Err(RestorationChainModelError::UnsupportedSchemaVersion {
                expected: RESTORATION_CHAIN_SCHEMA_VERSION,
                actual: self.schema_version,
            });
        }
        validate_f64_range("dry_wet_mix", self.dry_wet_mix, 0.0, 1.0)?;
        validate_f64_range("output_trim_db", self.output_trim_db, -24.0, 12.0)?;
        if self.processing_order.len() != RestorationModuleOrder::ALL.len() {
            return Err(RestorationChainModelError::InvalidProcessingOrderLength {
                expected: RestorationModuleOrder::ALL.len(),
                actual: self.processing_order.len(),
            });
        }
        let mut seen = BTreeSet::new();
        for module in &self.processing_order {
            if !seen.insert(*module) {
                return Err(RestorationChainModelError::DuplicateModuleInOrder {
                    module: module.as_str().to_string(),
                });
            }
        }
        self.de_click.validate()?;
        self.de_clip.validate()?;
        self.de_hum.validate()?;
        self.de_noise.validate()?;
        if let Some(fingerprint) = &self.noise_fingerprint {
            fingerprint.validate()?;
        }
        if let Some(preset_id) = &self.active_preset_id {
            validate_preset_id(preset_id)?;
        }
        if self.custom_presets.len() > MAX_BATCH_PRESETS {
            return Err(RestorationChainModelError::TooManyPresets {
                max: MAX_BATCH_PRESETS,
                actual: self.custom_presets.len(),
            });
        }
        for (key, preset) in &self.custom_presets {
            if key != &preset.preset_id {
                return Err(RestorationChainModelError::PresetIdKeyMismatch {
                    key: key.clone(),
                    preset_id: preset.preset_id.clone(),
                });
            }
            preset.validate()?;
        }
        Ok(())
    }
}
