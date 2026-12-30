use crate::bundle::sha256_hex;
use crate::model::Project;

use super::error::FoleyModelError;
use super::types::{FOLEY_STUDIO_EXTENSION_KEY, FoleyStudioDocument};

pub fn load_foley_studio(
    project: &Project,
) -> Result<Option<FoleyStudioDocument>, FoleyModelError> {
    let Some(raw) = project.extra_fields.get(FOLEY_STUDIO_EXTENSION_KEY) else {
        return Ok(None);
    };
    let doc: FoleyStudioDocument = serde_json::from_value(raw.clone()).map_err(|err| {
        FoleyModelError::SerializationFailed {
            reason: err.to_string(),
        }
    })?;
    doc.validate()?;
    Ok(Some(doc))
}

pub fn save_foley_studio(
    project: &mut Project,
    doc: &FoleyStudioDocument,
) -> Result<(), FoleyModelError> {
    doc.validate()?;
    let value = serde_json::to_value(doc).map_err(|err| FoleyModelError::SerializationFailed {
        reason: err.to_string(),
    })?;
    project
        .extra_fields
        .insert(FOLEY_STUDIO_EXTENSION_KEY.to_string(), value);
    Ok(())
}

pub(crate) fn document_content_sha256(
    doc: &FoleyStudioDocument,
) -> Result<String, FoleyModelError> {
    doc.validate()?;
    let bytes = serde_json::to_vec(doc).map_err(|err| FoleyModelError::SerializationFailed {
        reason: err.to_string(),
    })?;
    Ok(sha256_hex(&bytes))
}
