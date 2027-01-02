use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_FIFTHS: i8 = -7;
const MAX_FIFTHS: i8 = 7;
const MIN_SEMITONE_DELTA: i8 = -12;
const MAX_SEMITONE_DELTA: i8 = 12;
const SEMITONES_PER_OCTAVE: i32 = 12;
const SHARP_ORDER: [char; 7] = ['F', 'C', 'G', 'D', 'A', 'E', 'B'];
const FLAT_ORDER: [char; 7] = ['B', 'E', 'A', 'D', 'G', 'C', 'F'];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyMode {
    Major,
    Minor,
}

impl fmt::Display for KeyMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Major => write!(f, "大调"),
            Self::Minor => write!(f, "小调"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccidentalKind {
    Sharp,
    Flat,
    Natural,
}

impl fmt::Display for AccidentalKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sharp => write!(f, "升号"),
            Self::Flat => write!(f, "降号"),
            Self::Natural => write!(f, "无升降号"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    fifths: i8,
    mode: KeyMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EnharmonicPair {
    pub sharp_fifths: i8,
    pub flat_fifths: i8,
    pub mode: KeyMode,
    pub tonic_pitch_class: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransposeSpec {
    pub source: KeySignature,
    pub target: KeySignature,
    pub semitone_delta: i8,
    pub prefer_enharmonic_simplification: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransposePlan {
    pub source: KeySignature,
    pub target: KeySignature,
    pub resolved_target: KeySignature,
    pub semitone_delta: i8,
    pub fifths_delta: i8,
    pub enharmonic_applied: bool,
    pub accidental_count: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySigValidationError {
    FifthsOutOfRange {
        fifths: i8,
        min: i8,
        max: i8,
    },
    SemitoneDeltaOutOfRange {
        delta: i8,
        min: i8,
        max: i8,
    },
    TransposeMismatch {
        expected_pitch_class: u8,
        actual_pitch_class: u8,
        delta: i8,
    },
    InvalidAccidentalOrder {
        expected: Vec<char>,
        actual: Vec<char>,
    },
    NonEnharmonicPair {
        left_fifths: i8,
        right_fifths: i8,
        mode: KeyMode,
    },
    UnsupportedPitchClass {
        pitch_class: u8,
    },
}

impl fmt::Display for KeySigValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FifthsOutOfRange { fifths, min, max } => {
                write!(
                    f,
                    "调号五度圈升降号计数 {fifths} 超出合法范围 [{min}, {max}]"
                )
            }
            Self::SemitoneDeltaOutOfRange { delta, min, max } => {
                write!(f, "移调半音偏移 {delta} 超出合法范围 [{min}, {max}]")
            }
            Self::TransposeMismatch {
                expected_pitch_class,
                actual_pitch_class,
                delta,
            } => {
                write!(
                    f,
                    "移调结果音级不匹配：偏移 {delta} 半音后期望音级 {expected_pitch_class}，实际为 {actual_pitch_class}"
                )
            }
            Self::InvalidAccidentalOrder { expected, actual } => {
                write!(
                    f,
                    "调号升降号音名顺序非法：期望 {:?}，实际 {:?}",
                    expected, actual
                )
            }
            Self::NonEnharmonicPair {
                left_fifths,
                right_fifths,
                mode,
            } => {
                write!(
                    f,
                    "调号 {left_fifths} 与 {right_fifths}（{mode}）不构成等音调关系"
                )
            }
            Self::UnsupportedPitchClass { pitch_class } => {
                write!(f, "音级编号 {pitch_class} 超出合法范围 [0, 11]")
            }
        }
    }
}

impl std::error::Error for KeySigValidationError {}

pub fn validate_fifths(fifths: i8) -> Result<(), KeySigValidationError> {
    if !(MIN_FIFTHS..=MAX_FIFTHS).contains(&fifths) {
        return Err(KeySigValidationError::FifthsOutOfRange {
            fifths,
            min: MIN_FIFTHS,
            max: MAX_FIFTHS,
        });
    }
    Ok(())
}

pub fn validate_semitone_delta(delta: i8) -> Result<(), KeySigValidationError> {
    if !(MIN_SEMITONE_DELTA..=MAX_SEMITONE_DELTA).contains(&delta) {
        return Err(KeySigValidationError::SemitoneDeltaOutOfRange {
            delta,
            min: MIN_SEMITONE_DELTA,
            max: MAX_SEMITONE_DELTA,
        });
    }
    Ok(())
}

impl KeySignature {
    pub fn new(fifths: i8, mode: KeyMode) -> Result<Self, KeySigValidationError> {
        validate_fifths(fifths)?;
        Ok(Self { fifths, mode })
    }

    pub fn fifths(self) -> i8 {
        self.fifths
    }

    pub fn mode(self) -> KeyMode {
        self.mode
    }

    pub fn accidental_kind(self) -> AccidentalKind {
        if self.fifths > 0 {
            AccidentalKind::Sharp
        } else if self.fifths < 0 {
            AccidentalKind::Flat
        } else {
            AccidentalKind::Natural
        }
    }

    pub fn accidental_count(self) -> u8 {
        self.fifths.unsigned_abs()
    }

    pub fn tonic_pitch_class(self) -> u8 {
        let major_pc = (i32::from(self.fifths) * 7).rem_euclid(SEMITONES_PER_OCTAVE);
        let offset = match self.mode {
            KeyMode::Major => 0,
            KeyMode::Minor => 9,
        };
        ((major_pc + offset).rem_euclid(SEMITONES_PER_OCTAVE)) as u8
    }

    pub fn affected_letters(self) -> Vec<char> {
        let count = usize::from(self.accidental_count());
        if self.fifths > 0 {
            SHARP_ORDER[..count].to_vec()
        } else if self.fifths < 0 {
            FLAT_ORDER[..count].to_vec()
        } else {
            Vec::new()
        }
    }

    pub fn tonic_label(self) -> &'static str {
        match (self.mode, self.fifths) {
            (KeyMode::Major, -7) => "Cb",
            (KeyMode::Major, -6) => "Gb",
            (KeyMode::Major, -5) => "Db",
            (KeyMode::Major, -4) => "Ab",
            (KeyMode::Major, -3) => "Eb",
            (KeyMode::Major, -2) => "Bb",
            (KeyMode::Major, -1) => "F",
            (KeyMode::Major, 0) => "C",
            (KeyMode::Major, 1) => "G",
            (KeyMode::Major, 2) => "D",
            (KeyMode::Major, 3) => "A",
            (KeyMode::Major, 4) => "E",
            (KeyMode::Major, 5) => "B",
            (KeyMode::Major, 6) => "F#",
            (KeyMode::Major, 7) => "C#",
            (KeyMode::Minor, -7) => "Abm",
            (KeyMode::Minor, -6) => "Ebm",
            (KeyMode::Minor, -5) => "Bbm",
            (KeyMode::Minor, -4) => "Fm",
            (KeyMode::Minor, -3) => "Cm",
            (KeyMode::Minor, -2) => "Gm",
            (KeyMode::Minor, -1) => "Dm",
            (KeyMode::Minor, 0) => "Am",
            (KeyMode::Minor, 1) => "Em",
            (KeyMode::Minor, 2) => "Bm",
            (KeyMode::Minor, 3) => "F#m",
            (KeyMode::Minor, 4) => "C#m",
            (KeyMode::Minor, 5) => "G#m",
            (KeyMode::Minor, 6) => "D#m",
            (KeyMode::Minor, 7) => "A#m",
            _ => "?",
        }
    }

    pub fn enharmonic_equivalent(self) -> Option<Self> {
        let eq_fifths = if self.fifths >= 5 {
            self.fifths - 12
        } else if self.fifths <= -5 {
            self.fifths + 12
        } else {
            return None;
        };
        if (MIN_FIFTHS..=MAX_FIFTHS).contains(&eq_fifths) {
            Some(Self {
                fifths: eq_fifths,
                mode: self.mode,
            })
        } else {
            None
        }
    }

    pub fn canonical_simplest(self) -> Self {
        match self.enharmonic_equivalent() {
            Some(eq) if eq.accidental_count() < self.accidental_count() => eq,
            _ => self,
        }
    }
}

pub fn validate_accidental_order(
    fifths: i8,
    letters: &[char],
) -> Result<(), KeySigValidationError> {
    validate_fifths(fifths)?;
    let expected = KeySignature {
        fifths,
        mode: KeyMode::Major,
    }
    .affected_letters();
    if expected != letters {
        return Err(KeySigValidationError::InvalidAccidentalOrder {
            expected,
            actual: letters.to_vec(),
        });
    }
    Ok(())
}

pub fn are_enharmonic(left: KeySignature, right: KeySignature) -> bool {
    left.mode == right.mode
        && left.fifths != right.fifths
        && left.tonic_pitch_class() == right.tonic_pitch_class()
}

pub fn validate_enharmonic_pair(
    left: KeySignature,
    right: KeySignature,
) -> Result<EnharmonicPair, KeySigValidationError> {
    validate_fifths(left.fifths)?;
    validate_fifths(right.fifths)?;
    if !are_enharmonic(left, right) {
        return Err(KeySigValidationError::NonEnharmonicPair {
            left_fifths: left.fifths,
            right_fifths: right.fifths,
            mode: left.mode,
        });
    }
    let (sharp_fifths, flat_fifths) = if left.fifths > right.fifths {
        (left.fifths, right.fifths)
    } else {
        (right.fifths, left.fifths)
    };
    Ok(EnharmonicPair {
        sharp_fifths,
        flat_fifths,
        mode: left.mode,
        tonic_pitch_class: left.tonic_pitch_class(),
    })
}

pub fn list_enharmonic_pairs(mode: KeyMode) -> Vec<EnharmonicPair> {
    let mut pairs = Vec::new();
    for sharp in 5..=7 {
        let flat = sharp - 12;
        let left = KeySignature {
            fifths: sharp,
            mode,
        };
        pairs.push(EnharmonicPair {
            sharp_fifths: sharp,
            flat_fifths: flat,
            mode,
            tonic_pitch_class: left.tonic_pitch_class(),
        });
    }
    pairs
}

pub fn build_circle_of_fifths_map(mode: KeyMode) -> BTreeMap<i8, u8> {
    let mut map = BTreeMap::new();
    for fifths in MIN_FIFTHS..=MAX_FIFTHS {
        let ks = KeySignature { fifths, mode };
        map.insert(fifths, ks.tonic_pitch_class());
    }
    map
}

pub fn distinct_pitch_classes(mode: KeyMode) -> BTreeSet<u8> {
    build_circle_of_fifths_map(mode).values().copied().collect()
}

pub fn transpose_key_signature(
    source: KeySignature,
    semitone_delta: i8,
    prefer_flat: bool,
) -> Result<KeySignature, KeySigValidationError> {
    validate_fifths(source.fifths)?;
    validate_semitone_delta(semitone_delta)?;
    let target_pc = ((i32::from(source.tonic_pitch_class()) + i32::from(semitone_delta))
        .rem_euclid(SEMITONES_PER_OCTAVE)) as u8;
    key_signature_for_pitch_class(target_pc, source.mode, prefer_flat)
}

pub fn key_signature_for_pitch_class(
    pitch_class: u8,
    mode: KeyMode,
    prefer_flat: bool,
) -> Result<KeySignature, KeySigValidationError> {
    if pitch_class >= SEMITONES_PER_OCTAVE as u8 {
        return Err(KeySigValidationError::UnsupportedPitchClass { pitch_class });
    }
    let mut candidates = Vec::new();
    for fifths in MIN_FIFTHS..=MAX_FIFTHS {
        let ks = KeySignature { fifths, mode };
        if ks.tonic_pitch_class() == pitch_class {
            candidates.push(ks);
        }
    }
    candidates.sort_by_key(|ks| {
        let sign_penalty = if prefer_flat {
            if ks.fifths <= 0 { 0u8 } else { 1u8 }
        } else if ks.fifths >= 0 {
            0u8
        } else {
            1u8
        };
        (ks.accidental_count(), sign_penalty, ks.fifths)
    });
    candidates
        .first()
        .copied()
        .ok_or(KeySigValidationError::UnsupportedPitchClass { pitch_class })
}

pub fn validate_transpose_spec(
    spec: &TransposeSpec,
) -> Result<TransposePlan, KeySigValidationError> {
    validate_fifths(spec.source.fifths)?;
    validate_fifths(spec.target.fifths)?;
    validate_semitone_delta(spec.semitone_delta)?;

    let expected_pc = ((i32::from(spec.source.tonic_pitch_class())
        + i32::from(spec.semitone_delta))
    .rem_euclid(SEMITONES_PER_OCTAVE)) as u8;
    let actual_pc = spec.target.tonic_pitch_class();
    if expected_pc != actual_pc {
        return Err(KeySigValidationError::TransposeMismatch {
            expected_pitch_class: expected_pc,
            actual_pitch_class: actual_pc,
            delta: spec.semitone_delta,
        });
    }

    let resolved_target = if spec.prefer_enharmonic_simplification {
        spec.target.canonical_simplest()
    } else {
        spec.target
    };
    let enharmonic_applied = resolved_target.fifths != spec.target.fifths;
    Ok(TransposePlan {
        source: spec.source,
        target: spec.target,
        resolved_target,
        semitone_delta: spec.semitone_delta,
        fifths_delta: resolved_target.fifths - spec.source.fifths,
        enharmonic_applied,
        accidental_count: resolved_target.accidental_count(),
    })
}

#[cfg(test)]
mod tests;
