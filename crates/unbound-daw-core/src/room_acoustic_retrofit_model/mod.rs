pub mod compliance;
pub mod csv_export;
pub mod formulas;
pub mod types;

#[cfg(test)]
mod tests;

pub use compliance::{evaluate_retrofit_plan, standard_target_envelope};
pub use csv_export::export_retrofit_ledger_csv;
pub use formulas::{predict_arau_puchades_rt60_seconds, predict_rt60_seconds};
pub use types::{
    AcousticMaterialSpec, AcousticStandardTemplate, RETROFIT_OCTAVE_COUNT,
    RETROFIT_OCTAVE_FREQS_HZ, ROOM_RETROFIT_SCHEMA_KEY, ROOM_RETROFIT_SCHEMA_VERSION,
    RetrofitComplianceGrade, RetrofitError, RetrofitSimulationReport, ReverberationFormula,
    RoomAcousticRetrofitModel, StandardTargetEnvelope, SurfaceTreatmentPatch, fnv1a_64,
};
