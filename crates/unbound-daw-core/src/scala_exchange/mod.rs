pub mod error;
pub mod kbm;
pub mod mpe_bridge;
pub mod mts;
pub mod scl;

#[cfg(test)]
mod tests;

pub use error::{ScalaExchangeError, ScalaParseError};
pub use kbm::{MAX_KBM_MAP_SIZE, MAX_MIDI_KEY, ScalaKbmDoc, format_kbm, parse_kbm};
pub use mpe_bridge::{
    DEFAULT_SCALA_MPE_BEND_RANGE_SEMITONES, MAX_MPE_BEND_RANGE_SEMITONES,
    MIN_MPE_BEND_RANGE_SEMITONES, MPE_PITCH_BEND_CENTER, MPE_PITCH_BEND_MAX, MpeMicrotonalBend,
    compute_mpe_bend_for_freq, is_within_default_mpe_bend_limits,
    recommended_mpe_bend_range_for_cent_precision,
};
pub use mts::{
    MTS_BULK_DUMP_SYSEX_LEN, MTS_FRACTION_STEPS, MTS_MAX_TOTAL_UNITS, MTS_NAME_BYTE_LEN,
    MTS_SINGLE_NOTE_SYSEX_LEN, MtsFrequencyWord, decode_mts_bulk_dump_sysex,
    encode_mts_bulk_dump_sysex, encode_mts_single_note_sysex, freq_hz_to_mts_word,
    mts_word_to_freq_hz,
};
pub use scl::{
    DEFAULT_MIDDLE_MIDI_KEY, DEFAULT_REFERENCE_FREQ_HZ, DEFAULT_REFERENCE_MIDI_KEY,
    MAX_SCL_DEGREES, MIN_SCL_DEGREES, ScalaPitchValue, ScalaScaleDoc, evaluate_scala_table_hz,
    format_scl, parse_scl,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TuningKeyFreqSnapshot {
    pub entries_hz: [f64; 128],
    pub active: [bool; 128],
    pub reference_freq_hz: f64,
}

impl TuningKeyFreqSnapshot {
    #[must_use]
    pub fn from_optional_table(table: &[Option<f64>; 128], reference_freq_hz: f64) -> Self {
        let mut entries_hz = [0.0f64; 128];
        let mut active = [false; 128];
        for (idx, maybe_hz) in table.iter().enumerate() {
            if let Some(hz) = *maybe_hz {
                entries_hz[idx] = hz;
                active[idx] = true;
            }
        }
        Self {
            entries_hz,
            active,
            reference_freq_hz,
        }
    }
}
