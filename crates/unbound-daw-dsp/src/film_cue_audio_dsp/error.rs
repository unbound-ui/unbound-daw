use thiserror::Error;

use crate::film_cue_audio_dsp::ltc_codec::LtcFrameRate;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FilmCueAudioError {
    #[error("invalid sample rate: must be finite and within 8000..=384000 Hz")]
    InvalidSampleRate,
    #[error("invalid timecode {hours:02}:{minutes:02}:{seconds:02}:{frames:02} for {rate:?}")]
    InvalidTimecode {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: LtcFrameRate,
    },
    #[error("invalid configuration parameter: {0}")]
    InvalidConfig(&'static str),
    #[error("event queue capacity exceeded: max {max_capacity}")]
    EventCapacityExceeded { max_capacity: usize },
    #[error("invalid render length: {frames} frames")]
    InvalidRenderLength { frames: usize },
}
