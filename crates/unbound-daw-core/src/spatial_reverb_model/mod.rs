pub mod error;
pub mod extension;
pub mod materials;
pub mod params;
pub mod persistence;
pub mod presets;
pub mod room;

#[cfg(test)]
mod tests;

pub use error::SpatialReverbModelError;
pub use extension::{
    SPATIAL_REVERB_ISOLATED_SIBLING_KEYS, SpatialReverbDualProjectState,
    SpatialReverbExtensionDescriptor, SpatialReverbExtensionHealth, SpatialReverbIrPackage,
    TrueStereoConvIrPackage, analyze_spatial_reverb_iso3382, convert_conv_room_to_synth,
    convert_conv_sculpt_to_synth, convert_early_to_ir_synth, convert_placement_to_ir_synth,
    convert_room_to_ir_synth, convert_tail_to_ir_synth, load_project_convolution_reverb_optional,
    load_project_spatial_or_conv_reverb, load_project_spatial_reverb_optional,
    spatial_reverb_extension_descriptor, spatial_reverb_health_check,
    store_project_convolution_reverb_optional, store_project_spatial_and_conv_reverb,
    store_project_spatial_reverb_optional, sync_conv_room_to_spatial_state,
    sync_room_geometry_to_conv_spec, synthesize_conv_ir_and_iso3382,
    synthesize_spatial_reverb_ir_package,
};
pub use materials::{
    ABSORPTION_BAND_FREQS_HZ, MAX_ABSORPTION_COEFF, MAX_SCATTERING_COEFF, MIN_ABSORPTION_COEFF,
    MIN_SCATTERING_COEFF, WALL_FACE_COUNT, WallFace, WallMaterialPreset, WallMaterialSpec,
};
pub use params::{
    AcousticPlacementSpec, DEFAULT_EAR_SPACING_M, EarlyReflectionSpec, FdnTailSpec,
    MAX_AIR_ABSORPTION_SCALE, MAX_DIFFUSION_PCT, MAX_DRY_WET_PCT, MAX_EAR_SPACING_M,
    MAX_EARLY_MAX_ORDER, MAX_EARLY_WINDOW_MS, MAX_HIGH_CROSSOVER_HZ, MAX_LEVEL_DB,
    MAX_LOW_CROSSOVER_HZ, MAX_MOD_DEPTH_CENTS, MAX_MOD_RATE_HZ, MAX_PRE_DELAY_MS, MAX_RT60_S,
    MAX_STEREO_WIDTH_PCT, MIN_AIR_ABSORPTION_SCALE, MIN_DIFFUSION_PCT, MIN_DRY_WET_PCT,
    MIN_EAR_SPACING_M, MIN_EARLY_MAX_ORDER, MIN_EARLY_WINDOW_MS, MIN_HIGH_CROSSOVER_HZ,
    MIN_LEVEL_DB, MIN_LOW_CROSSOVER_HZ, MIN_MOD_DEPTH_CENTS, MIN_MOD_RATE_HZ, MIN_PRE_DELAY_MS,
    MIN_RT60_S, MIN_STEREO_WIDTH_PCT,
};
pub use persistence::{
    SPATIAL_REVERB_EXTENSION_KEY, SPATIAL_REVERB_SCHEMA_VERSION_V1, SpatialReverbProjectState,
    load_project_spatial_reverb, store_project_spatial_reverb,
};
pub use presets::{SpatialReverbPreset, builtin_presets, find_builtin_preset};
pub use room::{
    MAX_ROOM_HEIGHT_M, MAX_ROOM_LENGTH_M, MAX_ROOM_WIDTH_M, MAX_WALL_SPLAY_DEG, MIN_ROOM_HEIGHT_M,
    MIN_ROOM_LENGTH_M, MIN_ROOM_WIDTH_M, MIN_WALL_SPLAY_DEG, RoomGeometrySpec,
    WALL_SAFETY_MARGIN_M,
};
