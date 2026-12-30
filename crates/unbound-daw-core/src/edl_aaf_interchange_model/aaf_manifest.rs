use crate::edl_aaf_interchange_model::edl_codec::validate_document_integrity;
use crate::edl_aaf_interchange_model::error::InterchangeError;
use crate::edl_aaf_interchange_model::types::{EDL_AAF_SCHEMA_KEY, InterchangeDocument};

pub fn encode_aaf_manifest_json(doc: &InterchangeDocument) -> Result<String, InterchangeError> {
    if doc.schema_key != EDL_AAF_SCHEMA_KEY {
        return Err(InterchangeError::Codec(format!(
            "不支持的清单模式标识: {}",
            doc.schema_key
        )));
    }
    validate_document_integrity(doc)?;
    serde_json::to_string_pretty(doc)
        .map_err(|err| InterchangeError::Codec(format!("JSON 序列化失败: {err}")))
}

pub fn decode_aaf_manifest_json(input: &str) -> Result<InterchangeDocument, InterchangeError> {
    let doc: InterchangeDocument = serde_json::from_str(input)
        .map_err(|err| InterchangeError::Codec(format!("JSON 反序列化失败: {err}")))?;
    if doc.schema_key != EDL_AAF_SCHEMA_KEY {
        return Err(InterchangeError::Codec(format!(
            "不支持的清单模式标识: {}",
            doc.schema_key
        )));
    }
    validate_document_integrity(&doc)?;
    Ok(doc)
}
