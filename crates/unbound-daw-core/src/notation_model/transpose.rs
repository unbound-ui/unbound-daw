use super::ast::{InstrumentProfile, KeySignature, NotationModelError, TranspositionPreset};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranspositionSpec {
    pub preset: TranspositionPreset,
    pub written_minus_sounding_semitones: i8,
    pub key_fifths_delta: i8,
}

impl TranspositionSpec {
    pub const fn for_preset(preset: TranspositionPreset) -> Self {
        match preset {
            TranspositionPreset::ConcertC => Self {
                preset,
                written_minus_sounding_semitones: 0,
                key_fifths_delta: 0,
            },
            TranspositionPreset::Bb => Self {
                preset,
                written_minus_sounding_semitones: 2,
                key_fifths_delta: 2,
            },
            TranspositionPreset::Eb => Self {
                preset,
                written_minus_sounding_semitones: 9,
                key_fifths_delta: 3,
            },
            TranspositionPreset::F => Self {
                preset,
                written_minus_sounding_semitones: 7,
                key_fifths_delta: 1,
            },
        }
    }
}

pub fn instrument_for_preset(name: &str, preset: TranspositionPreset) -> InstrumentProfile {
    let spec = TranspositionSpec::for_preset(preset);
    InstrumentProfile {
        name: String::from(name),
        transposition: preset,
        written_minus_sounding_semitones: spec.written_minus_sounding_semitones,
        key_fifths_delta: spec.key_fifths_delta,
    }
}

pub fn sounding_to_written(
    sounding_midi: u8,
    preset: TranspositionPreset,
) -> Result<u8, NotationModelError> {
    if sounding_midi > 127 {
        return Err(NotationModelError::InvalidMidiPitch(sounding_midi));
    }
    let spec = TranspositionSpec::for_preset(preset);
    let written = i16::from(sounding_midi) + i16::from(spec.written_minus_sounding_semitones);
    if !(0..=127).contains(&written) {
        return Err(NotationModelError::InvalidMidiPitch(sounding_midi));
    }
    Ok(written as u8)
}

pub fn written_to_sounding(
    written_midi: u8,
    preset: TranspositionPreset,
) -> Result<u8, NotationModelError> {
    if written_midi > 127 {
        return Err(NotationModelError::InvalidMidiPitch(written_midi));
    }
    let spec = TranspositionSpec::for_preset(preset);
    let sounding = i16::from(written_midi) - i16::from(spec.written_minus_sounding_semitones);
    if !(0..=127).contains(&sounding) {
        return Err(NotationModelError::InvalidMidiPitch(written_midi));
    }
    Ok(sounding as u8)
}

pub fn transpose_key_signature(
    concert_key: KeySignature,
    preset: TranspositionPreset,
) -> KeySignature {
    let spec = TranspositionSpec::for_preset(preset);
    let mut fifths = i16::from(concert_key.fifths) + i16::from(spec.key_fifths_delta);
    while fifths > 7 {
        fifths -= 12;
    }
    while fifths < -7 {
        fifths += 12;
    }
    KeySignature {
        fifths: fifths as i8,
        mode: concert_key.mode,
    }
}
