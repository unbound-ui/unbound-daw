pub mod cue_synth;
pub mod engine;
pub mod error;
pub mod ltc_codec;

#[cfg(test)]
mod tests;

pub use cue_synth::{
    ClickEvent, ClickFrequencies, ClickKind, DEFAULT_CLICK_BEAT_FREQ_HZ,
    DEFAULT_CLICK_COUNT_IN_ACCENT_FREQ_HZ, DEFAULT_CLICK_COUNT_IN_BEAT_FREQ_HZ,
    DEFAULT_CLICK_DOWNBEAT_FREQ_HZ, DEFAULT_CLICK_DURATION_MS, DEFAULT_CLICK_GAIN,
    DEFAULT_CLICK_SUBDIVISION_FREQ_HZ, DEFAULT_STREAMER_DURATION_MS, DEFAULT_STREAMER_END_FREQ_HZ,
    DEFAULT_STREAMER_GAIN, DEFAULT_STREAMER_START_FREQ_HZ, DEFAULT_TWO_POP_DURATION_MS,
    DEFAULT_TWO_POP_FREQ_HZ, DEFAULT_TWO_POP_GAIN, MetronomeGridConfig, StreamerCueEvent,
    TwoPopEvent, synthesize_click_sample,
};
pub use engine::{
    CueAudioConfig, CueBlockTelemetry, CueOfflineRenderOutput, FilmCueAudioEngine,
    MAX_SCHEDULED_CLICKS, MAX_SCHEDULED_STREAMERS, MAX_SCHEDULED_TWO_POPS, SignalRouting,
};
pub use error::FilmCueAudioError;
pub use ltc_codec::{
    LTC_BITS_PER_FRAME, LTC_HALF_BITS_PER_FRAME, LTC_SYNC_WORD, LtcDecodedFrame, LtcFrameBits,
    LtcFrameRate, LtcStreamDecoder, LtcTimecode, encode_ltc_frame_bi_phase, evaluate_ltc_sample_at,
};
