use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::patch::GranularMorphPatch;
use super::{GRANMORPH_EXTENSION_KEY, GranMorphModelError};

pub fn encode_patch_canonical_json(
    patch: &GranularMorphPatch,
) -> Result<String, GranMorphModelError> {
    patch.validate()?;
    let canonical = patch.sanitized();
    serde_json::to_string(&canonical)
        .map_err(|err| GranMorphModelError::Serialization(err.to_string()))
}

pub fn decode_patch_json(raw: &str) -> Result<GranularMorphPatch, GranMorphModelError> {
    let parsed: GranularMorphPatch = serde_json::from_str(raw)
        .map_err(|err| GranMorphModelError::Deserialization(err.to_string()))?;
    parsed.validate()?;
    Ok(parsed.sanitized())
}

pub fn hash_patch_fnv1a64(patch: &GranularMorphPatch) -> u64 {
    let canonical = patch.sanitized();
    match serde_json::to_vec(&canonical) {
        Ok(bytes) => fnv1a_64(&bytes),
        Err(_) => fnv1a_64(GRANMORPH_EXTENSION_KEY.as_bytes()),
    }
}

pub fn load_project_granular_morph(
    project: &Project,
) -> Result<Option<GranularMorphPatch>, GranMorphModelError> {
    let Some(value) = project.extra_fields.get(GRANMORPH_EXTENSION_KEY) else {
        return Ok(None);
    };
    let parsed: GranularMorphPatch = serde_json::from_value(value.clone())
        .map_err(|err| GranMorphModelError::Deserialization(err.to_string()))?;
    parsed.validate()?;
    Ok(Some(parsed.sanitized()))
}

pub fn store_project_granular_morph(
    project: &mut Project,
    patch: &GranularMorphPatch,
) -> Result<(), GranMorphModelError> {
    patch.validate()?;
    let canonical = patch.sanitized();
    let value = serde_json::to_value(&canonical)
        .map_err(|err| GranMorphModelError::Serialization(err.to_string()))?;
    project
        .extra_fields
        .insert(GRANMORPH_EXTENSION_KEY.to_owned(), value);
    Ok(())
}
