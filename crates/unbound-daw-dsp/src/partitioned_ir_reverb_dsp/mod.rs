pub mod engine;
pub mod error;
pub mod fft;
pub mod partition;
pub mod post_fx;

#[cfg(test)]
mod tests;

pub use engine::{PartitionedIrReverbEngine, ReverbTelemetrySnapshot};
pub use error::{
    MAX_MAX_IR_SECONDS, MAX_SAMPLE_RATE_HZ, MIN_MAX_IR_SECONDS, MIN_SAMPLE_RATE_HZ,
    PartitionedReverbError,
};
pub use fft::{Complex64, Radix2FftPlan};
pub use partition::{
    HEAD_BLOCK_SIZE, MAX_SUPPORTED_IR_FRAMES, PartitionPlan, PreparedIrPartitionSet,
    STAGE_BLOCK_SIZES, STAGE_COUNT, STAGE_OFFSETS, convolve_direct_reference,
};
pub use post_fx::{linear_to_db_f32, sanitize_f32, sanitize_f64};
pub use unbound_daw_core::acoustic_ir_synthesizer::TrueStereoIrBuffer;
pub use unbound_daw_core::convolution_reverb_studio::{IrChannelTopology, ReverbSendModParams};
