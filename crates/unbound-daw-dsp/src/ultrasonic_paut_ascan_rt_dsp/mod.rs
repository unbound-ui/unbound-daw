pub mod beamformer;
pub mod config;
pub mod gate_detector;
pub mod processor;
pub mod tcg_envelope;

#[cfg(test)]
mod tests;

pub use config::{
    MAX_PAUT_DELAY_SAMPLES, MAX_PAUT_RT_CHANNELS, MAX_TCG_NODES, MeasurementGateRt,
    PAUT_DENORMAL_FLOOR, PautAscanDspConfig, PautDspError, TcgGainNodeRt,
};
pub use gate_detector::{GatePeakReading, PautAscanTelemetry};
pub use processor::UltrasonicPautAscanProcessor;
