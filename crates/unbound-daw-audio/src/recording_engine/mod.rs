pub mod latency_calibrator;
pub mod monitor_router;
pub mod punch_capture_driver;
pub mod slab_ring_pool;

#[cfg(test)]
mod tests;

use thiserror::Error;

pub use latency_calibrator::{
    LatencyCalibrationResult, LoopbackLatencyCalibrator, apply_latency_compensation,
};
pub use monitor_router::{InputMonitorMode, InputMonitorRouter, MonitorTransportState};
pub use punch_capture_driver::PunchCaptureDriver;
pub use slab_ring_pool::{
    CapturePoolConsumer, CapturePoolProducer, CapturePoolStats, DEFAULT_CAPTURE_RING_FRAMES,
    DEFAULT_SLAB_BLOCK_FRAMES, DEFAULT_SLAB_COUNT, PreRollHandleRing, PreallocatedCapturePool,
    StereoSlab,
};

#[derive(Debug, Clone, PartialEq, Error)]
pub enum RecordingEngineError {
    #[error("invalid sample rate {sample_rate_hz} Hz; expected 8000..=192000 Hz")]
    InvalidSampleRate { sample_rate_hz: u32 },
    #[error("invalid buffer capacity {capacity}; expected > 0")]
    InvalidCapacity { capacity: usize },
    #[error("invalid probe length {length}; expected >= 64")]
    InvalidProbeLength { length: usize },
    #[error("loopback recording too short ({recorded_len} frames) for probe ({probe_len} frames)")]
    RecordingTooShort {
        recorded_len: usize,
        probe_len: usize,
    },
    #[error("probe signal has zero energy")]
    ZeroEnergyProbe,
}
