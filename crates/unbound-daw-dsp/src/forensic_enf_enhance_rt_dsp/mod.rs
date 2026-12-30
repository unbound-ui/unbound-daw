pub mod enf_tracker;
pub mod notch_bank;
pub mod params;
pub mod processor;

pub use params::{
    FORENSIC_LIMITER_CEILING_DBFS, ForensicAuditionMode, ForensicEnfDspError,
    ForensicEnfEnhanceRtConfig, ForensicEnfEnhanceRtTelemetry, MAX_FORENSIC_NOTCH_HARMONICS,
    MAX_FORENSIC_RT_BLOCK_FRAMES, validate_config,
};
pub use processor::ForensicEnfEnhanceRtProcessor;

#[cfg(test)]
mod tests;
