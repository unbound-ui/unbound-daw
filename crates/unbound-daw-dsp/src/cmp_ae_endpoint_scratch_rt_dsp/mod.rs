mod processor;

pub use processor::{
    CMP_AE_BAND_COUNT, CMP_AE_WINDOW_LEN, CmpAeEndpointScratchProcessor, CmpRtDspConfig,
    CmpRtDspMetrics,
};

#[cfg(test)]
mod tests;
