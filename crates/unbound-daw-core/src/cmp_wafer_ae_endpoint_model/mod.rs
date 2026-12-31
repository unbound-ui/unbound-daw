mod codec;
mod evaluator;
mod types;

#[cfg(test)]
mod tests;

pub use codec::{
    compute_assessment_fingerprint, decode_extra_fields, encode_extra_fields, fnv1a_64,
    load_from_extra_fields, save_to_extra_fields, seal_assessment, verify_assessment_fingerprint,
};
pub use evaluator::{evaluate_cmp_endpoint, is_overpolish_exceeded};
pub use types::{
    CmpAeFeatureFrame, CmpEndpointAssessment, CmpLayerKind, CmpModelError, EXTRA_FIELDS_KEY,
    EndpointState, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME,
};
