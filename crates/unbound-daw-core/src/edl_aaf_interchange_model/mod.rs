pub mod aaf_manifest;
pub mod diff;
pub mod edl_codec;
pub mod error;
pub mod types;

#[cfg(test)]
mod tests;

pub use aaf_manifest::{decode_aaf_manifest_json, encode_aaf_manifest_json};
pub use diff::compute_conform_diff;
pub use edl_codec::{export_cmx3600_edl, parse_cmx3600_edl};
pub use error::InterchangeError;
pub use types::{
    ConformChangeKind, ConformDiffItem, ConformDiffReport, EDL_AAF_SCHEMA_KEY, EditEventNumber,
    FoleyLayerKind, FoleyLayerMarker, FoleyMarkerId, InterchangeDocument, InterchangeEditEvent,
    InterchangeFormat, MAX_FOLEY_MARKERS, MAX_INTERCHANGE_EVENTS, TrackLaneKind, TransitionKind,
};
