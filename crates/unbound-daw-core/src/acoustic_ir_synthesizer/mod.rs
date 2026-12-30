pub mod fft;
pub mod iso3382;
pub mod rng;
pub mod room_synth;
pub mod sculpt;
pub mod sweep;
pub mod types;
pub mod waterfall;

#[cfg(test)]
mod tests;

pub use iso3382::analyze_iso3382_metrics;
pub use rng::DeterministicRng;
pub use room_synth::{compute_sabine_eyring_rt60, synthesize_room_ir};
pub use sculpt::apply_ir_sculpting;
pub use sweep::{deconvolve_sweep_recording, generate_log_sine_sweep};
pub use types::{
    AcousticRoomSpec, AcousticSynthError, BAND_CENTERS_HZ, EnvelopeNode, IrSculptParams,
    Iso3382Metrics, SurfaceAbsorption6Band, SweepConfig, TrueStereoIrBuffer, WaterfallSlice,
};
pub use waterfall::extract_waterfall_slices;
