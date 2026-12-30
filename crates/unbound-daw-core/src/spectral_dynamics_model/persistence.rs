use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::ab_audition::{
    SpectralDynamicsSlotState, SpectralDynamicsStudioState, validate_studio_state,
};
use super::error::SpectralDynamicsModelError;
use super::types::{
    SPECTRAL_DYNAMICS_EXTENSION_KEY, SPECTRAL_DYNAMICS_SCHEMA_VERSION, normalize_signed_zero,
};

fn push_u8(buf: &mut Vec<u8>, value: u8) {
    buf.push(value);
}

fn push_bool(buf: &mut Vec<u8>, value: bool) {
    buf.push(u8::from(value));
}

fn push_u32(buf: &mut Vec<u8>, value: u32) {
    buf.extend_from_slice(&value.to_le_bytes());
}

fn push_f64(buf: &mut Vec<u8>, value: f64) {
    let normalized = normalize_signed_zero(value);
    buf.extend_from_slice(&normalized.to_bits().to_le_bytes());
}

fn push_str(buf: &mut Vec<u8>, value: &str) {
    push_u32(buf, value.len() as u32);
    buf.extend_from_slice(value.as_bytes());
}

fn push_opt_str(buf: &mut Vec<u8>, value: Option<&str>) {
    match value {
        Some(text) => {
            buf.push(1);
            push_str(buf, text);
        }
        None => {
            buf.push(0);
        }
    }
}

fn hash_slot_into(buf: &mut Vec<u8>, slot: &SpectralDynamicsSlotState) {
    push_u32(buf, slot.eq_nodes.len() as u32);
    for node in &slot.eq_nodes {
        push_u8(buf, node.node_id);
        push_bool(buf, node.enabled);
        push_bool(buf, node.solo);
        push_u8(buf, node.shape.tag());
        push_u8(buf, node.channel_mode.tag());
        push_f64(buf, node.freq_hz);
        push_f64(buf, node.static_gain_db);
        push_f64(buf, node.q);
        push_bool(buf, node.dynamic_enabled);
        push_f64(buf, node.dynamic_range_db);
        push_f64(buf, node.threshold_db);
        push_bool(buf, node.auto_threshold);
        push_f64(buf, node.knee_db);
        push_f64(buf, node.attack_ms);
        push_f64(buf, node.release_ms);
        push_bool(buf, node.use_external_sidechain);
    }

    push_bool(buf, slot.resonance.enabled);
    push_u8(buf, slot.resonance.character.tag());
    push_f64(buf, slot.resonance.depth);
    push_f64(buf, slot.resonance.sharpness);
    push_f64(buf, slot.resonance.selectivity);
    push_f64(buf, slot.resonance.attack_ms);
    push_f64(buf, slot.resonance.release_ms);
    push_f64(buf, slot.resonance.stereo_link);
    push_f64(buf, slot.resonance.low_cut_hz);
    push_f64(buf, slot.resonance.high_cut_hz);
    for weight in &slot.resonance.weight_nodes {
        push_bool(buf, weight.enabled);
        push_f64(buf, weight.freq_hz);
        push_f64(buf, weight.weight_gain_db);
        push_f64(buf, weight.q);
    }
    push_bool(buf, slot.resonance.use_external_sidechain);
    push_f64(buf, slot.resonance.wet_mix);

    push_bool(buf, slot.transient.enabled);
    for freq in slot.transient.crossover_hz {
        push_f64(buf, freq);
    }
    for band in &slot.transient.bands {
        push_bool(buf, band.enabled);
        push_bool(buf, band.solo);
        push_bool(buf, band.mute);
        push_f64(buf, band.transient_gain_db);
        push_f64(buf, band.sustain_gain_db);
        push_f64(buf, band.sensitivity);
        push_f64(buf, band.fast_attack_ms);
        push_f64(buf, band.slow_release_ms);
    }
    push_f64(buf, slot.transient.wet_mix);

    push_f64(buf, slot.sidechain_hpf_hz);
    push_f64(buf, slot.sidechain_lpf_hz);
    push_f64(buf, slot.output_trim_db);
}

pub fn state_fnv1a_checksum(
    state: &SpectralDynamicsStudioState,
) -> Result<u64, SpectralDynamicsModelError> {
    validate_studio_state(state)?;

    let mut bytes = Vec::with_capacity(1024);
    push_str(&mut bytes, SPECTRAL_DYNAMICS_EXTENSION_KEY);
    push_u32(&mut bytes, state.schema_version);
    push_u8(&mut bytes, state.active_slot.tag());
    hash_slot_into(&mut bytes, &state.slot_a);
    hash_slot_into(&mut bytes, &state.slot_b);
    push_bool(&mut bytes, state.auto_gain_match);
    push_bool(&mut bytes, state.bypass);
    push_u8(&mut bytes, state.listen_mode.tag());
    push_opt_str(&mut bytes, state.active_preset_id.as_deref());
    push_u32(&mut bytes, state.custom_presets.len() as u32);
    for (preset_id, preset_slot) in &state.custom_presets {
        push_str(&mut bytes, preset_id);
        hash_slot_into(&mut bytes, preset_slot);
    }

    Ok(fnv1a_64(&bytes))
}

pub fn save_spectral_dynamics_state(
    project: &mut Project,
    state: &SpectralDynamicsStudioState,
) -> Result<(), SpectralDynamicsModelError> {
    validate_studio_state(state)?;
    let value =
        serde_json::to_value(state).map_err(|err| SpectralDynamicsModelError::Serialization {
            message: err.to_string(),
        })?;
    project
        .extra_fields
        .insert(SPECTRAL_DYNAMICS_EXTENSION_KEY.to_owned(), value);
    Ok(())
}

pub fn load_spectral_dynamics_state(
    project: &Project,
) -> Result<Option<SpectralDynamicsStudioState>, SpectralDynamicsModelError> {
    let Some(value) = project.extra_fields.get(SPECTRAL_DYNAMICS_EXTENSION_KEY) else {
        return Ok(None);
    };
    let version = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or(SpectralDynamicsModelError::MissingSchemaVersion)?;
    let version_u32 = u32::try_from(version).map_err(|_| {
        SpectralDynamicsModelError::UnsupportedSchemaVersion {
            found: u32::MAX,
            supported: SPECTRAL_DYNAMICS_SCHEMA_VERSION,
        }
    })?;
    if version_u32 != SPECTRAL_DYNAMICS_SCHEMA_VERSION {
        return Err(SpectralDynamicsModelError::UnsupportedSchemaVersion {
            found: version_u32,
            supported: SPECTRAL_DYNAMICS_SCHEMA_VERSION,
        });
    }

    let parsed: SpectralDynamicsStudioState =
        serde_json::from_value(value.clone()).map_err(|err| {
            SpectralDynamicsModelError::Deserialization {
                message: err.to_string(),
            }
        })?;
    validate_studio_state(&parsed)?;
    Ok(Some(parsed))
}

pub fn remove_spectral_dynamics_state(project: &mut Project) -> bool {
    project
        .extra_fields
        .remove(SPECTRAL_DYNAMICS_EXTENSION_KEY)
        .is_some()
}
