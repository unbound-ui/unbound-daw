pub mod ab_autogain;
pub mod engine;
pub mod lr4_transient_dsp;
pub mod params;
pub mod resonance_ola_dsp;
pub mod telemetry;
pub mod tpt_svf_dyn_eq;

#[cfg(test)]
mod tests;

pub use ab_autogain::{AbCrossfadeState, AutoGainMatchController};
pub use engine::SpectralDynamicsStudioDsp;
pub use lr4_transient_dsp::Lr4TransientShaperDsp;
pub use params::{
    AuditionListenMode, ChannelProcessingMode, DynamicEqNodeParams, EqFilterShape,
    MultibandTransientParams, ResonanceCharacterMode, ResonanceWeightNodeParams, SPECDYN_FFT_SIZE,
    SPECDYN_HOP_SIZE, SPECDYN_MAX_EQ_NODES, SPECDYN_MAX_RESONANCE_WEIGHT_NODES,
    SPECDYN_TELEMETRY_BINS, SPECDYN_TRANSIENT_BANDS, SpectralDynamicsDspError,
    SpectralDynamicsDspParams, SpectralDynamicsSlotParams, SpectralResonanceParams,
    TransientBandParams, validate_dsp_params, validate_slot_params,
};
pub use resonance_ola_dsp::SpectralResonanceOlaDsp;
pub use telemetry::{LogBinMapper, SpectralDynamicsTelemetrySnapshot, TELEMETRY_FLOOR_DB};
pub use tpt_svf_dyn_eq::{TptSvfCoeffs, TptSvfDynamicEqBank, TptSvfState, compute_tpt_svf_coeffs};
