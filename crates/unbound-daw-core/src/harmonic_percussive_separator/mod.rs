pub mod codec;
pub mod copy;
pub mod error;
pub mod model;
pub mod scheduler;
pub mod validate;

#[cfg(test)]
mod tests;

pub use codec::{compute_plan_digest_fnv1a64, decode_stem_sep_plan, encode_stem_sep_plan};
pub use copy::{UI_COPY_CATALOG, mask_curve_label, separation_mode_label, stem_lane_label};
pub use error::StemSepPlanError;
pub use model::{
    MAX_BAND_RULES, MaskCurveKind, STEM_SEP_PLAN_EXTRA_FIELD_KEY, STEM_SEP_PLAN_SCHEMA_VERSION,
    SeparationMode, StemBandRule, StemLaneKind, StemSepPlan, default_stem_sep_plan,
};
pub use scheduler::{
    HpssBandDispatch, HpssDispatchPlan, HpssFrameSlice, HpssScheduleConfig,
    build_hpss_dispatch_plan, compute_soft_mask_pair,
};
pub use validate::validate_stem_sep_plan;
