use std::collections::BTreeMap;

use crate::project_template_foundry::error::TemplateFoundryError;
use crate::project_template_foundry::types::{
    TEMPLATE_FOUNDRY_EXT_KEY, TEMPLATE_FOUNDRY_SCHEMA_V1, TemplateFoundryMetadata,
};
use crate::project_template_foundry::validator::validate_template_metadata;

pub fn save_template_metadata(
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
    meta: &TemplateFoundryMetadata,
) -> Result<(), TemplateFoundryError> {
    validate_template_metadata(meta)?;
    let value = serde_json::to_value(meta)
        .map_err(|e| TemplateFoundryError::Serialization(e.to_string()))?;
    extra_fields.insert(TEMPLATE_FOUNDRY_EXT_KEY.to_string(), value);
    Ok(())
}

pub fn load_template_metadata(
    extra_fields: &BTreeMap<String, serde_json::Value>,
) -> Result<Option<TemplateFoundryMetadata>, TemplateFoundryError> {
    let Some(raw) = extra_fields.get(TEMPLATE_FOUNDRY_EXT_KEY) else {
        return Ok(None);
    };
    let meta: TemplateFoundryMetadata = serde_json::from_value(raw.clone())
        .map_err(|e| TemplateFoundryError::Serialization(e.to_string()))?;
    if meta.schema_version != TEMPLATE_FOUNDRY_SCHEMA_V1 {
        return Err(TemplateFoundryError::UnsupportedSchemaVersion(
            meta.schema_version,
        ));
    }
    validate_template_metadata(&meta)?;
    Ok(Some(meta))
}

pub fn encode_template_metadata_canonical(
    meta: &TemplateFoundryMetadata,
) -> Result<String, TemplateFoundryError> {
    validate_template_metadata(meta)?;
    serde_json::to_string(meta).map_err(|e| TemplateFoundryError::Serialization(e.to_string()))
}
