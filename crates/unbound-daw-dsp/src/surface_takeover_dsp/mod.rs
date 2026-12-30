pub mod feedback;
pub mod processor;
pub mod smoother_14bit;
pub mod takeover;
pub mod types;

#[cfg(test)]
mod tests;

pub use feedback::MotorFeedbackController;
pub use processor::{
    FixedEventRing, SurfaceTakeoverBank, SurfaceTakeoverChannel, render_channel_offline_reference,
};
pub use smoother_14bit::HighResSmoother;
pub use takeover::{TakeoverEngine, apply_accel_curve, decode_relative_ticks};
pub use types::{
    BIT7_MAX, BIT14_CENTER, BIT14_MAX, DEFAULT_ADC_DEADBAND_14BIT, DEFAULT_FEEDBACK_INTERVAL_MS,
    DEFAULT_HYSTERESIS_DEADBAND, DEFAULT_SAMPLE_RATE_HZ, DEFAULT_SMOOTH_TAU_MS,
    EVENT_RING_CAPACITY, FeedbackSuppressReason, HardwareInputEvent, HardwareInputKind,
    MAX_SURFACE_CHANNELS, MotorFeedbackConfig, MotorFeedbackFrame, RelativeAccelCurve,
    RelativeEncoderConfig, SURFACE_TAKEOVER_BLOCK_FRAMES, SmootherConfig, SmootherMode,
    SurfaceChannelConfig, TakeoverConfig, TakeoverMode, TakeoverStatus, TakeoverTelemetry,
    sanitize_unit, u7_to_unit, u14_to_unit, unit_to_u7, unit_to_u14,
};
