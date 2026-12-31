pub mod biquad;
pub mod processor;
pub mod types;

#[cfg(test)]
mod tests;

pub use biquad::design_riaa_coeffs;
pub use processor::VinylRiaaEllipticalProcessor;
pub use types::{BiquadCoeffs, RiaaFilterMode, VinylDspConfig, VinylDspError, VinylDspTelemetry};
