pub mod autosampler_plan;
pub mod error;
pub mod matrix;
pub mod persistence;
pub mod sfz_codec;
pub mod types;

pub use autosampler_plan::{
    AutoSamplerPhase, AutoSamplerProgressState, compile_autosampler_jobs, validate_scan_plan,
};
pub use error::InstrumentBuilderError;
pub use persistence::{
    decode_instrument_builder_json, decode_instrument_builder_json_or_default,
    encode_instrument_builder_json, load_instrument_builder, save_instrument_builder,
};
pub use sfz_codec::{export_sfz_v2, parse_sfz_v2};
pub use types::{
    AutoSamplerCaptureJob, AutoSamplerScanPlan, INSTRUMENT_BUILDER_EXTENSION_KEY,
    INSTRUMENT_BUILDER_SCHEMA_VERSION, InstrumentBuilderDocument, KeyswitchGroupId,
    KeyswitchGroupSpec, KeyzoneEntry, MAX_AUTOSAMPLE_STEPS, MAX_KEYSWITCH_GROUPS, MAX_KEYZONES,
    RoundRobinPolicy, ZoneId, ZoneLoopMode, ZoneLoopSpec, ZoneOverlap, ZoneTriggerKind,
    validate_keyzone,
};

#[cfg(test)]
mod tests;
