pub mod engine;
pub mod error;
pub mod harmonics;
pub mod rotation;
pub mod vbap;

#[cfg(test)]
mod tests;

pub use engine::{
    AmbisonicsHoaEngine, HoaEngineConfig, HoaOfflineRenderOutput, HoaSourceParams,
    HoaTelemetrySnapshot, render_hoa_offline,
};
pub use error::AmbisonicsHoaError;
pub use harmonics::{
    HOA1_CHANNEL_COUNT, HOA3_CHANNEL_COUNT, HoaOrder, SPREAD_ORDER_EXPONENT, SphericalDirection,
    acn_order, encode_hoa_gains, evaluate_sn3d_from_unit_vec, sanitize_f32, sanitize_f64,
    spread_order_weight,
};
pub use rotation::{HoaRotationAngles, HoaRotationMatrix, apply_hoa_rotation_block};
pub use vbap::{
    HoaDecodeMode, MAX_SPEAKERS, MAX_VBAP_PAIRS, MAX_VBAP_TRIANGLES, VbapSpeakerDecoder,
    atmos_704_speakers, max_re_order_weights, stereo_20_speakers, surround_50_speakers,
};
