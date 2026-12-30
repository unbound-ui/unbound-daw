pub mod error;
pub mod history;
pub mod operations;
pub mod persistence;
pub mod selection;
pub mod types;

#[cfg(test)]
mod tests;

pub use error::SpectralRepairError;
pub use history::{HistoryEntry, SpectralRepairHistoryStack};
pub use operations::{
    active_operations, append_operation, evaluate_restoration_quality, remove_operation,
    reorder_operation, set_operation_enabled, validate_document, validate_operation,
};
pub use persistence::{
    content_sha256, document_fnv1a_checksum, load_spectral_repair, remove_spectral_repair,
    save_spectral_repair,
};
pub use selection::{
    harmonic_partial_frequencies, point_in_selection, selection_bounding_box, validate_selection,
};
pub use types::{
    InterpolationDirection, MAX_FREQ_HZ, MAX_HARMONIC_PARTIALS, MAX_HISTORY_SNAPSHOTS,
    MAX_LASSO_VERTICES, MAX_REPAIR_OPERATIONS, MIN_FREQ_HZ, RepairOpId, RestorationQualityMetrics,
    SPECTRAL_REPAIR_EXTENSION_KEY, SPECTRAL_REPAIR_SCHEMA_VERSION, SpectralRepairDocument,
    SpectralRepairOpKind, SpectralRepairOperation, SpectralSelectionShape, TimeFreqPoint,
    normalize_signed_zero,
};
