pub mod codec;
pub mod engine;
pub mod error;
pub mod types;

#[cfg(test)]
mod tests;

pub use codec::{decode_adr_session_json, encode_adr_session_json};
pub use engine::{
    plan_beep_events, register_cue, register_take, select_circle_take, transition_cue_status,
    validate_adr_cue, validate_lip_sync_offset, validate_take_record,
};
pub use error::AdrSyncError;
pub use types::{
    ADR_SYNC_SCHEMA_KEY, AdrBeepCadence, AdrBeepEvent, AdrCharacterId, AdrCueEntry, AdrCueId,
    AdrCueStatus, AdrSessionState, AdrTakeId, AdrTakeRecord, FrameRateSpec,
    MAX_ADR_CUES_PER_SESSION, MAX_LIP_SYNC_TOLERANCE_SAMPLES, MAX_SUBFRAME_INDEX,
    MAX_TAKES_PER_CUE, MAX_TAKE_RATING, TimecodePosition,
};
