pub mod budget;
pub mod histogram;
pub mod soak_runner;
pub mod stress_harness;
pub mod telemetry;

pub use budget::{
    ALLOWED_BUFFER_FRAMES, ALLOWED_SAMPLE_RATES, CallbackSampleOutcome,
    MAX_VARIABLE_CALLBACK_FRAMES, OverloadLevel, OverloadThresholds, RealtimeBudgetMonitor,
    RtBudgetError, SLIDING_WINDOW_CAPACITY, StreamBufferConfig, VariableBufferPolicy,
};
pub use histogram::{CallbackDurationHistogram, HISTOGRAM_BUCKET_COUNT};
pub use soak_runner::{
    DEFAULT_SOAK_FRAME_PATTERN, DEFAULT_SUSTAINED_BACKPRESSURE_WINDOWS, SoakClockMode,
    SoakGateThresholds, SoakGateVerdict, SoakReport, SoakRunner, SoakRunnerConfig, SoakRunnerError,
    SoakStepSample, SoakTrendWindow, detect_sustained_backpressure,
};
pub use stress_harness::{
    CallbackStepReport, RealtimeStressHarness, StressHarnessConfig, StressRunSummary, TruePeakMeter,
};
pub use telemetry::{
    RealtimePerfSnapshot, TelemetryPublisher, TelemetrySubscriber, create_telemetry_channel,
};
