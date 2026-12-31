pub mod processor;
pub mod types;

pub use processor::BridgeAeHitTdoaRtProcessor;
pub use types::{
    AeDspConfig, MAX_ACTIVE_HITS, MAX_AE_CHANNELS, RtAeHitFrame, TdoaLocationEstimate,
};

#[cfg(test)]
mod tests;
