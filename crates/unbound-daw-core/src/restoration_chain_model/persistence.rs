use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::model::Project;
use crate::restoration_chain_model::error::RestorationChainModelError;
use crate::restoration_chain_model::types::{
    DeClickParams, DeClipParams, DeHumParams, DeNoiseParams, NoiseFingerprintMetadata,
    RESTORATION_CHAIN_EXTENSION_KEY, RestorationBatchPreset, RestorationChainConfig,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersistedRestorationChain {
    pub checksum_fnv1a_64: u64,
    pub payload: RestorationChainConfig,
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn normalize_de_click(params: &mut DeClickParams) {
    params.sensitivity = normalize_zero(params.sensitivity);
    params.preserve_transients = normalize_zero(params.preserve_transients);
}

fn normalize_de_clip(params: &mut DeClipParams) {
    params.threshold_linear = normalize_zero(params.threshold_linear);
    params.makeup_headroom_db = normalize_zero(params.makeup_headroom_db);
    params.ar_blend = normalize_zero(params.ar_blend);
}

fn normalize_de_hum(params: &mut DeHumParams) {
    params.base_freq_hz = normalize_zero(params.base_freq_hz);
    params.notch_q = normalize_zero(params.notch_q);
    params.max_depth_db = normalize_zero(params.max_depth_db);
}

fn normalize_de_noise(params: &mut DeNoiseParams) {
    params.reduction_db = normalize_zero(params.reduction_db);
    params.sensitivity_db = normalize_zero(params.sensitivity_db);
    params.dd_alpha = normalize_zero(params.dd_alpha);
    params.freq_smoothing = normalize_zero(params.freq_smoothing);
}

fn normalize_fingerprint(fp: &mut NoiseFingerprintMetadata) {
    fp.sample_rate_hz = normalize_zero(fp.sample_rate_hz);
    for value in &mut fp.band_floor_db {
        *value = normalize_zero(*value);
    }
}

fn normalize_preset(preset: &mut RestorationBatchPreset) {
    normalize_de_click(&mut preset.de_click);
    normalize_de_clip(&mut preset.de_clip);
    normalize_de_hum(&mut preset.de_hum);
    normalize_de_noise(&mut preset.de_noise);
    preset.dry_wet_mix = normalize_zero(preset.dry_wet_mix);
    preset.output_trim_db = normalize_zero(preset.output_trim_db);
}

fn normalize_config(cfg: &RestorationChainConfig) -> RestorationChainConfig {
    let mut normalized = cfg.clone();
    normalized.dry_wet_mix = normalize_zero(normalized.dry_wet_mix);
    normalized.output_trim_db = normalize_zero(normalized.output_trim_db);
    normalize_de_click(&mut normalized.de_click);
    normalize_de_clip(&mut normalized.de_clip);
    normalize_de_hum(&mut normalized.de_hum);
    normalize_de_noise(&mut normalized.de_noise);
    if let Some(fp) = &mut normalized.noise_fingerprint {
        normalize_fingerprint(fp);
    }
    for preset in normalized.custom_presets.values_mut() {
        normalize_preset(preset);
    }
    normalized
}

pub fn chain_fnv1a_checksum(
    cfg: &RestorationChainConfig,
) -> Result<u64, RestorationChainModelError> {
    let normalized = normalize_config(cfg);
    let bytes = serde_json::to_vec(&normalized)
        .map_err(|err| RestorationChainModelError::Serialization(err.to_string()))?;
    Ok(fnv1a_64(&bytes))
}

pub fn save_restoration_chain(
    project: &mut Project,
    cfg: &RestorationChainConfig,
) -> Result<u64, RestorationChainModelError> {
    cfg.validate()?;
    let normalized = normalize_config(cfg);
    let checksum = chain_fnv1a_checksum(&normalized)?;
    let envelope = PersistedRestorationChain {
        checksum_fnv1a_64: checksum,
        payload: normalized,
    };
    let value = serde_json::to_value(&envelope)
        .map_err(|err| RestorationChainModelError::Serialization(err.to_string()))?;
    project
        .extra_fields
        .insert(RESTORATION_CHAIN_EXTENSION_KEY.to_string(), value);
    Ok(checksum)
}

pub fn load_restoration_chain(
    project: &Project,
) -> Result<Option<RestorationChainConfig>, RestorationChainModelError> {
    let Some(value) = project.extra_fields.get(RESTORATION_CHAIN_EXTENSION_KEY) else {
        return Ok(None);
    };
    let envelope: PersistedRestorationChain = serde_json::from_value(value.clone())
        .map_err(|err| RestorationChainModelError::Deserialization(err.to_string()))?;
    envelope.payload.validate()?;
    let actual = chain_fnv1a_checksum(&envelope.payload)?;
    if actual != envelope.checksum_fnv1a_64 {
        return Err(RestorationChainModelError::ChecksumMismatch {
            expected: envelope.checksum_fnv1a_64,
            actual,
        });
    }
    Ok(Some(envelope.payload))
}

pub fn remove_restoration_chain(project: &mut Project) -> bool {
    project
        .extra_fields
        .remove(RESTORATION_CHAIN_EXTENSION_KEY)
        .is_some()
}
