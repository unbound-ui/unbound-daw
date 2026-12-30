pub mod error;
pub mod frame_rate;
pub mod persistence;
pub mod ruler;
pub mod timecode;

#[cfg(test)]
mod tests;

pub use error::FilmTimecodeError;
pub use frame_rate::{ALL_FILM_FRAME_RATES, FilmFrameRate, SubframeMode};
pub use persistence::{
    FILM_SCORING_EXTENSION_KEY, FILM_SCORING_SCHEMA_VERSION, FilmScoringSettings,
    decode_film_scoring_json, decode_film_scoring_value, encode_film_scoring_json,
    encode_film_scoring_value, load_film_scoring_settings, remove_film_scoring_settings,
    save_film_scoring_settings,
};
pub use ruler::{TimecodeRulerTick, TimecodeRulerTickKind, generate_timecode_ruler_ticks};
pub use timecode::{
    SmpteTimecode, apply_frame_offset, apply_subframe_offset, parse_smpte_timecode,
    sample_frame_to_tc, tc_to_sample_frame, tc_to_seconds_rational, tc_to_total_frames,
    tc_to_total_subframes, total_frames_to_tc, total_subframes_to_tc,
};
