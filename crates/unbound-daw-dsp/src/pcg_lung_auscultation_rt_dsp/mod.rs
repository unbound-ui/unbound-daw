mod config;
mod filterbank;
mod lung_detector;
mod pcg_envelope;
mod processor;

#[cfg(test)]
mod tests;

pub use config::{
    AUSCULTATION_DENORMAL_FLOOR, AUSCULTATION_SPECTROGRAM_BINS, CardiopulmDspConfig,
    CardiopulmDspError, CardiopulmRtTelemetry,
};
pub use processor::PcgLungAuscultationRtProcessor;
