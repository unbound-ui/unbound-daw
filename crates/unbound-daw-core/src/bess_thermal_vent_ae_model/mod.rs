mod codec;
mod eval;
mod types;

#[cfg(test)]
mod tests;

pub use codec::{
    decode_extra_fields, encode_extra_fields, load_from_extra_fields, save_to_extra_fields,
};
pub use eval::{active_rack_ids, evaluate_bess_thermal_stage, fnv1a_64};
pub use types::{
    BessAeObservationFrame, BessModelError, BessThermalAssessment, CellChemistryKind,
    EXTRA_FIELDS_KEY, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, MAX_AE_CHANNELS_PER_RACK,
    MAX_BESS_RACKS, ThermalRunawayStage,
};
