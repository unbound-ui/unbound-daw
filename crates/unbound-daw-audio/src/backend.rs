use thiserror::Error;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::DspError;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("plan queue is full")]
    PlanQueueFull,
    #[error("command queue is full")]
    CommandQueueFull,
    #[error("automation patch queue is full")]
    AutomationPatchQueueFull,
    #[error("audio backend is already running")]
    BackendAlreadyRunning,
    #[error("audio backend is not running")]
    BackendNotRunning,
    #[error("manual step is only available in ManualStep mode")]
    ManualStepUnsupported,
    #[error("no audio output device available")]
    NoOutputDevice,
    #[error("no audio input device available")]
    NoInputDevice,
    #[error("audio input device '{0}' not found")]
    InputDeviceNotFound(String),
    #[error("audio input device '{0}' is already open")]
    InputDeviceAlreadyOpen(String),
    #[error("unsupported audio stream configuration: {0}")]
    UnsupportedStreamConfig(String),
    #[error("failed to build audio stream: {0}")]
    StreamBuildFailed(String),
    #[error("failed to start audio stream: {0}")]
    StreamPlayFailed(String),
    #[error(transparent)]
    Dsp(#[from] DspError),
}

pub trait AudioBackend {
    fn sample_rate(&self) -> SampleRate;
    fn start(&mut self) -> Result<(), AudioError>;
    fn stop(&mut self) -> Result<(), AudioError>;
    fn is_running(&self) -> bool;
}
