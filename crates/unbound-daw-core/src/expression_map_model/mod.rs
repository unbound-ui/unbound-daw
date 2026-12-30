pub mod error;
pub mod persistence;
pub mod presets;
pub mod types;

#[cfg(test)]
mod tests;

pub use error::ExpressionMapError;
pub use persistence::{
    EXPRESSION_MAPS_STUDIO_EXTENSION_KEY, EXPRESSION_MAPS_STUDIO_SCHEMA_VERSION,
    ExpressionMapsStudioState, decode_expression_maps_json, encode_expression_maps_json,
    load_expression_maps_from_project, load_or_default_expression_maps_from_project,
    save_expression_maps_to_project,
};
pub use presets::{
    build_brass_preset, build_builtin_presets, build_choir_harp_preset, build_percussion_preset,
    build_section_preset, build_strings_preset, build_woodwinds_preset,
};
pub use types::{
    ArticulationGroup, ArticulationGroupId, ArticulationGroupModePolicy, ArticulationMode,
    ArticulationSlot, DynamicCrossfadeRule, ExpressionMapPreset, LookaheadClampPolicy,
    LookaheadCompensationSpec, LookaheadUnit, MAX_CC1_GAMMA, MAX_COLOR_ROLE_INDEX,
    MAX_LOOKAHEAD_MS, MAX_LOOKAHEAD_SAMPLES, MAX_LOOKAHEAD_TICKS, MAX_MIDI_CHANNEL, MAX_MIDI_VALUE,
    MAX_MUTUAL_EXCLUSION_GROUPS, MAX_TRIGGERS_PER_SLOT, MIN_CC1_GAMMA, OrchestralSectionPreset,
    TrackExpressionMapBinding, TriggerAction,
};
