pub mod persistence;
pub mod types;
pub mod validation;

#[cfg(test)]
mod tests;

pub use persistence::{
    decode_envelope, encode_envelope, load_from_extra_fields, save_to_extra_fields,
};
pub use types::{
    ACDRUM_EXTRA_FIELD_KEY, ACDRUM_MIC_BUS_COUNT, ACDRUM_PIECE_COUNT, ACDRUM_SCHEMA_VERSION,
    AbSlot, AcousticDrumEngineState, AcousticDrumModelError, AcousticDrumStudioState,
    DrumPieceConfig, DrumPieceId, MicBusId, MicChannelConfig, PersistedAcousticDrumEnvelope,
    RoomProfileKind, ShellMaterialKind, StudioMicGeometryConfig,
};
pub use validation::{
    MAX_BLEED_SCALE, MAX_HPF_HZ, MAX_MASTER_OUTPUT_DB, MAX_OVERHEAD_HEIGHT_M,
    MAX_OVERHEAD_SPREAD_M, MAX_PIECE_GAIN_DB, MAX_ROOM_DECAY_S, MAX_ROOM_DISTANCE_M,
    MAX_ROOM_WIDTH_M, MAX_VELOCITY_CURVE, MIN_BLEED_SCALE, MIN_HPF_HZ, MIN_MASTER_OUTPUT_DB,
    MIN_OVERHEAD_HEIGHT_M, MIN_OVERHEAD_SPREAD_M, MIN_PIECE_GAIN_DB, MIN_ROOM_DECAY_S,
    MIN_ROOM_DISTANCE_M, MIN_ROOM_WIDTH_M, MIN_VELOCITY_CURVE, validate_geometry,
};
