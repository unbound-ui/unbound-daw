pub mod error;
pub mod persistence;
pub mod rtpc;
pub mod segment;
pub mod state_machine;
pub mod stinger;
pub mod transition;

#[cfg(test)]
mod tests;

pub use error::AdaptiveMusicError;
pub use persistence::{
    ADAPTIVE_MUSIC_EXTENSION_KEY, ADAPTIVE_MUSIC_SCHEMA_VERSION, AdaptiveMusicDocument,
    decode_adaptive_music_json, encode_adaptive_music_json, load_adaptive_music_from_project,
    save_adaptive_music_to_project,
};
pub use rtpc::{
    CurveInterpolation, MAX_RTPC_CURVE_Y, MAX_RTPC_PARAMS, MAX_RTPC_SMOOTH_MS, MIN_RTPC_CURVE_Y,
    MIN_RTPC_SMOOTH_MS, RtpcCurvePoint, RtpcId, RtpcLayerBinding, RtpcParameterSpec,
};
pub use segment::{
    CustomCueMarker, MAX_CUSTOM_CUES_PER_SEGMENT, MAX_LAYER_GAIN_DB, MAX_LAYER_PAN,
    MAX_TIME_SIG_NUMERATOR, MAX_VERTICAL_LAYERS_PER_SEGMENT, MIN_LAYER_GAIN_DB, MIN_LAYER_PAN,
    MIN_TIME_SIG_NUMERATOR, MusicSegmentSpec, SegmentId, VerticalLayerId, VerticalTrackLayer,
};
pub use state_machine::{
    StateGroup, StateGroupId, StateSwitchRoute, StateValueId, SwitchGroup, SwitchGroupId,
    SwitchValueId,
};
pub use stinger::{
    MAX_STINGER_DUCK_DB, MAX_STINGER_DUCK_TIME_MS, MIN_STINGER_DUCK_DB, MIN_STINGER_DUCK_TIME_MS,
    StingerId, StingerRuleSpec,
};
pub use transition::{
    CrossfadeCurveKind, MAX_TRANSITION_FADE_MS, MAX_TRANSITION_OFFSET_MS, MIN_TRANSITION_FADE_MS,
    MIN_TRANSITION_OFFSET_MS, SegmentMatcher, SyncPointPolicy, TransitionFadeSpec,
    TransitionRuleSpec,
};
