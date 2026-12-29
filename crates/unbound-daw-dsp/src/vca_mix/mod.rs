pub mod processor;

pub use processor::{
    DEFAULT_VCA_SMOOTHING_TAU_MS, MAX_VCA_LINEAR_GAIN, MAX_VCA_SMOOTHING_TAU_MS,
    MIN_VCA_SMOOTHING_TAU_MS, VcaGainProcessor, VcaMixConfig, VcaMixError, VcaPostFaderSend,
    VcaRenderedStereo, VcaStereoTrackSlice, VcaTrackGainRamp, compile_vca_block_ramps,
    render_vca_chunked_single_track, render_vca_offline_single_track,
};
