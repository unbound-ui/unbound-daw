use crate::preset_library::types::{
    PRESET_SCHEMA_VERSION_V1, PresetBundleV1, PresetEnvelopeV1, PresetLibraryError, PresetPayload,
};
use crate::preset_library::validate::validate_preset_envelope;
use crate::sampler_mastering::{MacroBankSpec, MasteringChainSpec, SamplerMatrixSpec};

fn normalize_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn normalize_macro_bank(bank: &mut MacroBankSpec) {
    for slot in &mut bank.slots {
        slot.value = normalize_f64(slot.value);
        for binding in &mut slot.bindings {
            binding.min_value = normalize_f64(binding.min_value);
            binding.max_value = normalize_f64(binding.max_value);
        }
    }
}

fn normalize_sampler_matrix(matrix: &mut SamplerMatrixSpec) {
    matrix.choke_fade_ms = normalize_f64(matrix.choke_fade_ms);
    for zone in &mut matrix.zones {
        zone.pitch_cents = normalize_f64(zone.pitch_cents);
        zone.gain_db = normalize_f64(zone.gain_db);
        zone.pan = normalize_f64(zone.pan);
        zone.filter_adsr.cutoff_hz = normalize_f64(zone.filter_adsr.cutoff_hz);
        zone.filter_adsr.resonance = normalize_f64(zone.filter_adsr.resonance);
        zone.filter_adsr.attack_ms = normalize_f64(zone.filter_adsr.attack_ms);
        zone.filter_adsr.decay_ms = normalize_f64(zone.filter_adsr.decay_ms);
        zone.filter_adsr.sustain = normalize_f64(zone.filter_adsr.sustain);
        zone.filter_adsr.release_ms = normalize_f64(zone.filter_adsr.release_ms);
        zone.filter_adsr.envelope_amount = normalize_f64(zone.filter_adsr.envelope_amount);
    }
}

fn normalize_mastering_chain(chain: &mut MasteringChainSpec) {
    if let Some(sidechain) = &mut chain.sidechain {
        sidechain.threshold_db = normalize_f64(sidechain.threshold_db);
        sidechain.ratio = normalize_f64(sidechain.ratio);
        sidechain.attack_ms = normalize_f64(sidechain.attack_ms);
        sidechain.release_ms = normalize_f64(sidechain.release_ms);
        sidechain.knee_db = normalize_f64(sidechain.knee_db);
        sidechain.wet_mix = normalize_f64(sidechain.wet_mix);
    }
    for band in &mut chain.dynamic_eq_bands {
        band.frequency_hz = normalize_f64(band.frequency_hz);
        band.q = normalize_f64(band.q);
        band.static_gain_db = normalize_f64(band.static_gain_db);
        band.dynamic_threshold_db = normalize_f64(band.dynamic_threshold_db);
        band.max_dynamic_gain_db = normalize_f64(band.max_dynamic_gain_db);
        band.attack_ms = normalize_f64(band.attack_ms);
        band.release_ms = normalize_f64(band.release_ms);
    }
    chain.limiter.true_peak_ceiling_dbtp = normalize_f64(chain.limiter.true_peak_ceiling_dbtp);
    chain.limiter.release_ms = normalize_f64(chain.limiter.release_ms);
    chain.limiter.lookahead_ms = normalize_f64(chain.limiter.lookahead_ms);
    chain.limiter.target_lufs = normalize_f64(chain.limiter.target_lufs);
    chain.saturation_drive_db = normalize_f64(chain.saturation_drive_db);
    chain.stereo_width = normalize_f64(chain.stereo_width);
}

pub fn canonicalize_preset_envelope(
    envelope: &PresetEnvelopeV1,
) -> Result<PresetEnvelopeV1, PresetLibraryError> {
    validate_preset_envelope(envelope)?;
    let mut normalized = envelope.clone();
    match &mut normalized.payload {
        PresetPayload::SynthPatch(payload) => {
            for value in payload.default_params.values_mut() {
                *value = normalize_f64(*value);
            }
            if let Some(bank) = &mut payload.macro_bank {
                normalize_macro_bank(bank);
            }
        }
        PresetPayload::DrumSamplerKit(payload) => {
            normalize_sampler_matrix(&mut payload.matrix);
            if let Some(bank) = &mut payload.macro_bank {
                normalize_macro_bank(bank);
            }
        }
        PresetPayload::MasteringChain(payload) => {
            normalize_mastering_chain(&mut payload.chain);
            if let Some(bank) = &mut payload.macro_bank {
                normalize_macro_bank(bank);
            }
        }
    }
    Ok(normalized)
}

fn check_raw_schema_version(raw_value: &serde_json::Value) -> Result<(), PresetLibraryError> {
    let obj = raw_value
        .as_object()
        .ok_or_else(|| PresetLibraryError::Json {
            message: "root preset JSON value must be an object".to_string(),
        })?;
    let version_val = obj
        .get("schema_version")
        .ok_or(PresetLibraryError::MissingSchemaVersion)?;
    let found_u64 = version_val
        .as_u64()
        .ok_or_else(|| PresetLibraryError::Json {
            message: "schema_version must be an unsigned integer".to_string(),
        })?;
    let found = u32::try_from(found_u64).unwrap_or(u32::MAX);
    if found != PRESET_SCHEMA_VERSION_V1 {
        return Err(PresetLibraryError::UnsupportedSchemaVersion {
            found,
            expected: PRESET_SCHEMA_VERSION_V1,
        });
    }
    Ok(())
}

pub fn export_preset_json(envelope: &PresetEnvelopeV1) -> Result<String, PresetLibraryError> {
    let canonical = canonicalize_preset_envelope(envelope)?;
    let mut json = serde_json::to_string_pretty(&canonical)?;
    json.push('\n');
    Ok(json)
}

pub fn import_preset_json(input: &str) -> Result<PresetEnvelopeV1, PresetLibraryError> {
    let raw_value: serde_json::Value = serde_json::from_str(input)?;
    check_raw_schema_version(&raw_value)?;
    let envelope: PresetEnvelopeV1 = serde_json::from_str(input)?;
    canonicalize_preset_envelope(&envelope)
}

pub fn export_bundle_json(presets: &[PresetEnvelopeV1]) -> Result<String, PresetLibraryError> {
    if presets.is_empty() {
        return Err(PresetLibraryError::EmptyBatch);
    }
    let mut canonical_presets = Vec::with_capacity(presets.len());
    for preset in presets {
        canonical_presets.push(canonicalize_preset_envelope(preset)?);
    }
    canonical_presets.sort_by(|a, b| a.metadata.id.cmp(&b.metadata.id));
    let bundle = PresetBundleV1::new(canonical_presets);
    let mut json = serde_json::to_string_pretty(&bundle)?;
    json.push('\n');
    Ok(json)
}

pub fn import_bundle_json(input: &str) -> Result<PresetBundleV1, PresetLibraryError> {
    let raw_value: serde_json::Value = serde_json::from_str(input)?;
    check_raw_schema_version(&raw_value)?;
    let bundle: PresetBundleV1 = serde_json::from_str(input)?;
    if bundle.presets.is_empty() {
        return Err(PresetLibraryError::EmptyBatch);
    }
    let mut canonical_presets = Vec::with_capacity(bundle.presets.len());
    for preset in &bundle.presets {
        canonical_presets.push(canonicalize_preset_envelope(preset)?);
    }
    Ok(PresetBundleV1::new(canonical_presets))
}
