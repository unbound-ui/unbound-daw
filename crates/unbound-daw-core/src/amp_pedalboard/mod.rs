pub mod commands;
pub mod model;
pub mod presets;

#[cfg(test)]
mod tests;

pub use commands::{
    AmpPedalboardCommand, AmpPedalboardHistory, AmpPedalboardUndoRecord,
    apply_amp_pedalboard_command, redo_amp_pedalboard_record, undo_amp_pedalboard_record,
};
pub use model::{
    AMP_PEDALBOARD_EXTENSION_KEY, AmpHeadSpec, AmpPedalboardError, AmpPedalboardProjectState,
    AmpRigState, AmpTopology, CabIrSource, CabModel, CabRigSpec, CustomIrSourceRef, DualMicSpec,
    MAX_CUSTOM_IR_CHANNELS, MAX_CUSTOM_IR_DURATION_MS, MAX_CUSTOM_IR_FILE_BYTES,
    MAX_CUSTOM_IR_SAMPLE_RATE_HZ, MAX_DRY_WET_MIX, MAX_GATE_RELEASE_MS, MAX_GATE_THRESHOLD_DB,
    MAX_MASTER_VOLUME_DB, MAX_MIC_ANGLE_DEG, MAX_MIC_AXIS_OFFSET, MAX_MIC_BLEND, MAX_MIC_DELAY_MS,
    MAX_MIC_DISTANCE_CM, MAX_NORM_PARAM, MAX_OUTPUT_GAIN_DB, MAX_PEDAL_PARAMS, MAX_PEDAL_SLOTS,
    MAX_PRESET_NAME_LEN, MAX_PRESET_TAG_LEN, MAX_PRESET_TAGS, MAX_TIGHT_HPF_HZ,
    MIN_CUSTOM_IR_CHANNELS, MIN_CUSTOM_IR_DURATION_MS, MIN_CUSTOM_IR_SAMPLE_RATE_HZ,
    MIN_DRY_WET_MIX, MIN_GATE_RELEASE_MS, MIN_GATE_THRESHOLD_DB, MIN_MASTER_VOLUME_DB,
    MIN_MIC_ANGLE_DEG, MIN_MIC_AXIS_OFFSET, MIN_MIC_BLEND, MIN_MIC_DELAY_MS, MIN_MIC_DISTANCE_CM,
    MIN_NORM_PARAM, MIN_OUTPUT_GAIN_DB, MIN_TIGHT_HPF_HZ, MicModel, MicPlacementSpec,
    NoiseGateSpec, OversamplingFactor, PedalKind, PedalSlotId, PedalSlotSpec, PedalZone,
    PedalboardSpec, validate_amp_head, validate_amp_rig, validate_cab_rig, validate_custom_ir_ref,
    validate_dual_mic, validate_finite_in_range, validate_mic_placement, validate_noise_gate,
    validate_pedal_slot, validate_pedalboard, validate_project_amp_pedalboard,
};
pub use presets::{
    FACTORY_AMP_PRESET_COUNT, FactoryAmpPreset, PresetCategoryZh, build_factory_amp_presets,
    decode_amp_pedalboard_json, encode_amp_pedalboard_json, find_factory_amp_preset,
    load_project_amp_pedalboard, store_project_amp_pedalboard, validate_factory_amp_preset,
};
