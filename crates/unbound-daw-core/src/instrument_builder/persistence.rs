use crate::model::Project;

use super::error::InstrumentBuilderError;
use super::types::{
    INSTRUMENT_BUILDER_EXTENSION_KEY, INSTRUMENT_BUILDER_SCHEMA_VERSION, InstrumentBuilderDocument,
};

pub fn encode_instrument_builder_json(
    doc: &InstrumentBuilderDocument,
) -> Result<String, InstrumentBuilderError> {
    doc.validate()?;
    serde_json::to_string_pretty(doc)
        .map_err(|err| InstrumentBuilderError::Serialization(err.to_string()))
}

pub fn decode_instrument_builder_json(
    json: &str,
) -> Result<InstrumentBuilderDocument, InstrumentBuilderError> {
    let doc: InstrumentBuilderDocument = serde_json::from_str(json)
        .map_err(|err| InstrumentBuilderError::Deserialization(err.to_string()))?;
    if doc.schema_version != INSTRUMENT_BUILDER_SCHEMA_VERSION {
        return Err(InstrumentBuilderError::SchemaVersionMismatch {
            expected: INSTRUMENT_BUILDER_SCHEMA_VERSION,
            found: doc.schema_version,
        });
    }
    doc.validate()?;
    Ok(doc)
}

pub fn decode_instrument_builder_json_or_default(json: &str) -> InstrumentBuilderDocument {
    decode_instrument_builder_json(json).unwrap_or_default()
}

pub fn load_instrument_builder(
    project: &Project,
) -> Result<Option<InstrumentBuilderDocument>, InstrumentBuilderError> {
    let Some(raw) = project.extra_fields.get(INSTRUMENT_BUILDER_EXTENSION_KEY) else {
        return Ok(None);
    };
    let doc: InstrumentBuilderDocument = serde_json::from_value(raw.clone())
        .map_err(|err| InstrumentBuilderError::CorruptedPayload(err.to_string()))?;
    doc.validate()?;
    Ok(Some(doc))
}

pub fn save_instrument_builder(
    project: &mut Project,
    doc: &InstrumentBuilderDocument,
) -> Result<(), InstrumentBuilderError> {
    doc.validate()?;
    let value = serde_json::to_value(doc)
        .map_err(|err| InstrumentBuilderError::Serialization(err.to_string()))?;
    project
        .extra_fields
        .insert(String::from(INSTRUMENT_BUILDER_EXTENSION_KEY), value);
    Ok(())
}
