use thiserror::Error;

use crate::modular_patch_graph::model::{MODULAR_PATCH_SCHEMA_VERSION_V1, ModularPatch};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PatchCodecError {
    #[error("unsupported patch schema_version {found}, expected {expected}")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("patch contains non-finite float value at {context}")]
    NonFiniteValue { context: String },
    #[error("failed to serialize patch json: {0}")]
    JsonSerialize(String),
    #[error("failed to parse patch json: {0}")]
    JsonParse(String),
    #[error("patch fnv1a checksum mismatch: expected {expected:#018x}, actual {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn canonicalize_f32(value: f32, context: &str) -> Result<f32, PatchCodecError> {
    if !value.is_finite() {
        return Err(PatchCodecError::NonFiniteValue {
            context: context.to_string(),
        });
    }
    if value == 0.0 { Ok(0.0) } else { Ok(value) }
}

fn canonicalize_patch_for_signing(patch: &ModularPatch) -> Result<ModularPatch, PatchCodecError> {
    if patch.schema_version != MODULAR_PATCH_SCHEMA_VERSION_V1 {
        return Err(PatchCodecError::UnsupportedSchemaVersion {
            found: patch.schema_version,
            expected: MODULAR_PATCH_SCHEMA_VERSION_V1,
        });
    }

    let mut normalized = patch.clone();
    normalized.checksum_fnv1a = 0;

    for (&module_id, module) in &mut normalized.modules {
        for (port_key, port) in &mut module.ports {
            port.default_value = canonicalize_f32(
                port.default_value,
                &format!("module.{}.port.{}.default_value", module_id.0, port_key),
            )?;
        }
        for (param_key, value) in &mut module.params {
            *value = canonicalize_f32(
                *value,
                &format!("module.{}.param.{}", module_id.0, param_key),
            )?;
        }
    }

    for (&cable_id, cable) in &mut normalized.cables {
        cable.attenuverter = canonicalize_f32(
            cable.attenuverter,
            &format!("cable.{}.attenuverter", cable_id.0),
        )?;
    }

    for slot in &mut normalized.macros {
        slot.value = canonicalize_f32(slot.value, &format!("macro.{}.value", slot.index))?;
        for (idx, binding) in slot.bindings.iter_mut().enumerate() {
            binding.min_value = canonicalize_f32(
                binding.min_value,
                &format!("macro.{}.binding.{}.min_value", slot.index, idx),
            )?;
            binding.max_value = canonicalize_f32(
                binding.max_value,
                &format!("macro.{}.binding.{}.max_value", slot.index, idx),
            )?;
        }
    }

    Ok(normalized)
}

pub fn compute_patch_checksum(patch: &ModularPatch) -> Result<u64, PatchCodecError> {
    let unsigned = canonicalize_patch_for_signing(patch)?;
    let payload_json = serde_json::to_string(&unsigned)
        .map_err(|err| PatchCodecError::JsonSerialize(err.to_string()))?;
    Ok(fnv1a_64(payload_json.as_bytes()))
}

pub fn serialize_patch_json(patch: &ModularPatch) -> Result<String, PatchCodecError> {
    let mut signed = canonicalize_patch_for_signing(patch)?;
    let payload_json = serde_json::to_string(&signed)
        .map_err(|err| PatchCodecError::JsonSerialize(err.to_string()))?;
    signed.checksum_fnv1a = fnv1a_64(payload_json.as_bytes());
    serde_json::to_string(&signed).map_err(|err| PatchCodecError::JsonSerialize(err.to_string()))
}

pub fn deserialize_patch_json(
    raw: &str,
    verify_checksum: bool,
) -> Result<ModularPatch, PatchCodecError> {
    let parsed: ModularPatch =
        serde_json::from_str(raw).map_err(|err| PatchCodecError::JsonParse(err.to_string()))?;

    if parsed.schema_version != MODULAR_PATCH_SCHEMA_VERSION_V1 {
        return Err(PatchCodecError::UnsupportedSchemaVersion {
            found: parsed.schema_version,
            expected: MODULAR_PATCH_SCHEMA_VERSION_V1,
        });
    }

    if verify_checksum {
        let expected = compute_patch_checksum(&parsed)?;
        if parsed.checksum_fnv1a != expected {
            return Err(PatchCodecError::ChecksumMismatch {
                expected,
                actual: parsed.checksum_fnv1a,
            });
        }
    }

    Ok(parsed)
}
