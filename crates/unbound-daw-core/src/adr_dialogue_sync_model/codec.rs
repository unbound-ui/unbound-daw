use crate::adr_dialogue_sync_model::engine::validate_adr_cue;
use crate::adr_dialogue_sync_model::error::AdrSyncError;
use crate::adr_dialogue_sync_model::types::{
    ADR_SYNC_SCHEMA_KEY, AdrSessionState, MAX_ADR_CUES_PER_SESSION,
};

fn validate_session(session: &AdrSessionState) -> Result<(), AdrSyncError> {
    if session.schema_key != ADR_SYNC_SCHEMA_KEY {
        return Err(AdrSyncError::Codec(format!(
            "不支持的模式标识: {}",
            session.schema_key
        )));
    }
    if session.sample_rate_hz == 0 {
        return Err(AdrSyncError::Codec("采样率必须大于零".to_string()));
    }
    if session.cues.len() > MAX_ADR_CUES_PER_SESSION {
        return Err(AdrSyncError::CueCapacityExceeded {
            max: MAX_ADR_CUES_PER_SESSION,
        });
    }
    for cue in session.cues.values() {
        validate_adr_cue(cue)?;
    }
    Ok(())
}

pub fn encode_adr_session_json(session: &AdrSessionState) -> Result<String, AdrSyncError> {
    validate_session(session)?;
    serde_json::to_string(session).map_err(|err| AdrSyncError::Codec(err.to_string()))
}

pub fn decode_adr_session_json(input: &str) -> Result<AdrSessionState, AdrSyncError> {
    let session: AdrSessionState =
        serde_json::from_str(input).map_err(|err| AdrSyncError::Codec(err.to_string()))?;
    validate_session(&session)?;
    Ok(session)
}
