use thiserror::Error;
use unbound_daw_core::groove_pool::GroovePoolError;
use unbound_daw_core::model::ModelError;
use unbound_daw_core::timebase::TimebaseError;

use crate::stretch::StretchError;

#[derive(Debug, Error)]
pub enum GrooveDspError {
    #[error(transparent)]
    Core(#[from] GroovePoolError),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Timebase(#[from] TimebaseError),
    #[error(transparent)]
    Stretch(#[from] StretchError),
    #[error("cannot extract groove from an empty midi clip")]
    EmptyMidiClip,
    #[error("stereo channel lengths mismatch: left={left_len}, right={right_len}")]
    ChannelLengthMismatch { left_len: usize, right_len: usize },
    #[error("cannot extract groove from empty audio buffer")]
    EmptyAudioBuffer,
    #[error("sample rate mismatch: tempo={tempo_hz} Hz, detector={detector_hz} Hz")]
    SampleRateMismatch { tempo_hz: u32, detector_hz: u32 },
    #[error("no transients detected in audio buffer")]
    NoTransientsDetected,
}
