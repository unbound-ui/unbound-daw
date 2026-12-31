pub mod acceptance;
pub mod csv_export;
pub mod dac_eval;
pub mod types;

#[cfg(test)]
mod tests;

pub use acceptance::evaluate_weld_acceptance;
pub use csv_export::export_weld_acceptance_csv;
pub use dac_eval::{interpolate_dac_reference_percent, relative_db_to_dac, validate_dac_curve};
pub use types::{
    AcceptanceCodeStandard, AcceptanceVerdict, DacReferencePoint, FlawEvaluationOutcome,
    FlawIndicationKind, InspectorReviewStatus, MAX_DAC_CURVE_POINTS, MAX_FLAW_INDICATIONS,
    WELD_FLAW_ACCEPTANCE_EXTRA_KEY, WELD_FLAW_SCHEMA_VERSION, WeldAcceptanceError,
    WeldFlawAcceptanceModel, WeldFlawIndication, fnv1a_64,
};
