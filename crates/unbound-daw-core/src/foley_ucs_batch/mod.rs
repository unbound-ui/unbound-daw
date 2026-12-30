pub mod error;
pub mod loudness_qc;
pub mod manifest_export;
pub mod naming;
pub mod scheduler;
pub mod ucs_catalog;

#[cfg(test)]
mod tests;

pub use error::FoleyBatchError;
pub use loudness_qc::{
    ConsistencyVerdict, FoleyBatchConsistencyReport, VariationAcousticMeasurement,
    VariationNormalizedOutcome, evaluate_batch_loudness_consistency,
};
pub use manifest_export::{export_ucs_manifest_csv, export_ucs_manifest_json};
pub use naming::{MAX_UCS_FILENAME_BYTES, UcsNamingRequest, format_ucs_filename};
pub use scheduler::{
    BatchNormalizeMode, FoleyBatchRenderJob, FoleyBatchScheduleConfig, MAX_BATCH_EXPORT_VARIATIONS,
    build_foley_batch_schedule,
};
pub use ucs_catalog::{
    UCS_SPEC_VERSION, UcsCategoryEntry, builtin_ucs_catalog, lookup_ucs_category,
    search_ucs_catalog,
};
