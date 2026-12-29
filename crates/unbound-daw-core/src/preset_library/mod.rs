pub mod builtins;
pub mod catalog;
pub mod codec;
pub mod factory_fx_chains;
pub mod factory_instruments;
pub mod types;
pub mod validate;

pub use builtins::build_builtin_presets;
pub use catalog::PresetCatalog;
pub use codec::{
    canonicalize_preset_envelope, export_bundle_json, export_preset_json, import_bundle_json,
    import_preset_json,
};
pub use factory_fx_chains::build_factory_fx_chain_presets;
pub use factory_instruments::build_factory_instrument_presets;
pub use types::{
    BatchImportOutcome, DrumSamplerPresetPayload, ImportAction, ImportConflictPolicy,
    ImportedPresetRecord, MAX_PRESET_CATEGORY_LEN, MAX_PRESET_ID_LEN, MAX_PRESET_TAG_LEN,
    MAX_PRESET_TAGS_PER_ITEM, MasteringChainPresetPayload, PRESET_SCHEMA_VERSION_V1,
    PresetBundleV1, PresetCategory, PresetEnvelopeV1, PresetId, PresetKind, PresetLibraryError,
    PresetMetadata, PresetPayload, PresetQuery, PresetSortOrder, PresetSummary, PresetTag,
    SynthPatchPresetPayload, TagMatchMode,
};
pub use validate::{normalize_tag_set, validate_preset_envelope, validate_preset_metadata};
