use crate::notation_layout::input_contract::{
    AccidentalKind, ClefKind, DurationKind, DynamicMarking,
};

pub const CLEF_TREBLE_PATH: &str = "M 0.60 3.20 C 0.35 3.20 0.20 2.95 0.25 2.70 C 0.32 2.32 0.78 2.25 0.98 2.52 C 1.18 2.78 1.05 3.28 0.65 3.42 C 0.12 3.60 -0.25 3.05 -0.15 2.35 C -0.02 1.45 0.85 0.82 0.88 -0.20 C 0.90 -0.78 0.65 -1.15 0.45 -1.00 C 0.25 -0.82 0.32 -0.15 0.48 0.55 L 0.78 3.95 C 0.82 4.38 0.52 4.65 0.22 4.55 C 0.02 4.48 -0.05 4.28 0.08 4.15 C 0.20 4.02 0.38 4.12 0.36 4.28";
pub const CLEF_BASS_PATH: &str = "M 0.10 0.75 C 0.10 0.18 0.62 -0.05 1.02 0.20 C 1.42 0.45 1.48 1.12 1.15 1.85 C 0.82 2.55 0.35 3.05 -0.05 3.35 M 1.68 0.52 A 0.16 0.16 0 1 0 1.68 0.53 Z M 1.68 1.48 A 0.16 0.16 0 1 0 1.68 1.49 Z";
pub const CLEF_ALTO_PATH: &str = "M 0.00 0.00 L 0.00 4.00 M 0.35 0.00 L 0.35 4.00 M 0.35 2.00 C 0.95 1.85 1.35 1.30 1.35 0.70 C 1.35 0.22 1.05 0.02 0.75 0.08 M 0.35 2.00 C 0.95 2.15 1.35 2.70 1.35 3.30 C 1.35 3.78 1.05 3.98 0.75 3.92";
pub const CLEF_TENOR_PATH: &str = "M 0.00 -1.00 L 0.00 3.00 M 0.35 -1.00 L 0.35 3.00 M 0.35 1.00 C 0.95 0.85 1.35 0.30 1.35 -0.30 C 1.35 -0.78 1.05 -0.98 0.75 -0.92 M 0.35 1.00 C 0.95 1.15 1.35 1.70 1.35 2.30 C 1.35 2.78 1.05 2.98 0.75 2.92";

pub const NOTEHEAD_SOLID_PATH: &str = "M -0.58 0.12 C -0.60 -0.25 -0.15 -0.52 0.28 -0.45 C 0.58 -0.40 0.62 -0.08 0.56 0.12 C 0.48 0.38 0.05 0.54 -0.30 0.46 C -0.52 0.41 -0.57 0.26 -0.58 0.12 Z";
pub const NOTEHEAD_HALF_PATH: &str = "M -0.58 0.12 C -0.60 -0.25 -0.15 -0.52 0.28 -0.45 C 0.58 -0.40 0.62 -0.08 0.56 0.12 C 0.48 0.38 0.05 0.54 -0.30 0.46 C -0.52 0.41 -0.57 0.26 -0.58 0.12 Z M -0.36 0.14 C -0.20 0.26 0.22 0.10 0.36 -0.12 C 0.20 -0.26 -0.22 -0.10 -0.36 0.14 Z";
pub const NOTEHEAD_WHOLE_PATH: &str = "M -0.75 0.00 C -0.75 -0.32 -0.38 -0.50 0.00 -0.50 C 0.38 -0.50 0.75 -0.32 0.75 0.00 C 0.75 0.32 0.38 0.50 0.00 0.50 C -0.38 0.50 -0.75 0.32 -0.75 0.00 Z M -0.38 -0.08 C -0.34 0.18 -0.08 0.32 0.16 0.28 C 0.36 0.24 0.42 0.02 0.36 -0.16 C 0.28 -0.34 0.02 -0.36 -0.18 -0.28 C -0.32 -0.22 -0.39 -0.16 -0.38 -0.08 Z";

pub const FLAG_EIGHTH_UP_PATH: &str =
    "M 0.00 0.00 C 0.18 0.45 0.72 0.85 0.76 1.55 C 0.78 1.98 0.58 2.38 0.36 2.68";
pub const FLAG_EIGHTH_DOWN_PATH: &str =
    "M 0.00 0.00 C 0.18 -0.45 0.72 -0.85 0.76 -1.55 C 0.78 -1.98 0.58 -2.38 0.36 -2.68";
pub const FLAG_SIXTEENTH_UP_PATH: &str = "M 0.00 0.00 C 0.18 0.42 0.68 0.78 0.72 1.38 M 0.00 0.72 C 0.18 1.14 0.68 1.50 0.72 2.15 C 0.72 2.48 0.54 2.75 0.34 2.98";
pub const FLAG_SIXTEENTH_DOWN_PATH: &str = "M 0.00 0.00 C 0.18 -0.42 0.68 -0.78 0.72 -1.38 M 0.00 -0.72 C 0.18 -1.14 0.68 -1.50 0.72 -2.15 C 0.72 -2.48 0.54 -2.75 0.34 -2.98";
pub const FLAG_THIRTYSECOND_UP_PATH: &str = "M 0.00 0.00 C 0.16 0.35 0.62 0.65 0.66 1.18 M 0.00 0.62 C 0.16 0.97 0.62 1.27 0.66 1.80 M 0.00 1.24 C 0.16 1.59 0.62 1.89 0.66 2.45";
pub const FLAG_THIRTYSECOND_DOWN_PATH: &str = "M 0.00 0.00 C 0.16 -0.35 0.62 -0.65 0.66 -1.18 M 0.00 -0.62 C 0.16 -0.97 0.62 -1.27 0.66 -1.80 M 0.00 -1.24 C 0.16 -1.59 0.62 -1.89 0.66 -2.45";

pub const REST_WHOLE_PATH: &str = "M -0.58 -0.48 L 0.58 -0.48 L 0.58 0.02 L -0.58 0.02 Z";
pub const REST_HALF_PATH: &str = "M -0.58 -0.02 L 0.58 -0.02 L 0.58 0.48 L -0.58 0.48 Z";
pub const REST_QUARTER_PATH: &str = "M -0.22 -1.15 L 0.25 -0.48 L -0.20 0.10 L 0.30 0.72 C -0.05 0.58 -0.32 0.72 -0.24 1.05 C -0.20 1.20 -0.06 1.30 0.08 1.34";
pub const REST_EIGHTH_PATH: &str = "M -0.18 -0.32 A 0.18 0.18 0 1 0 -0.18 -0.31 Z M -0.12 -0.22 C 0.08 -0.18 0.28 -0.28 0.36 -0.45 L -0.16 1.05";
pub const REST_SIXTEENTH_PATH: &str = "M -0.20 -0.55 A 0.16 0.16 0 1 0 -0.20 -0.54 Z M -0.32 0.12 A 0.16 0.16 0 1 0 -0.32 0.13 Z M 0.38 -0.62 L -0.18 1.22 M -0.14 -0.46 C 0.08 -0.42 0.24 -0.50 0.35 -0.62 M -0.26 0.20 C -0.02 0.24 0.14 0.16 0.24 0.04";
pub const REST_THIRTYSECOND_PATH: &str = "M -0.14 -0.82 A 0.14 0.14 0 1 0 -0.14 -0.81 Z M -0.24 -0.20 A 0.14 0.14 0 1 0 -0.24 -0.19 Z M -0.34 0.42 A 0.14 0.14 0 1 0 -0.34 0.43 Z M 0.42 -0.88 L -0.22 1.38";

pub const ACCIDENTAL_SHARP_PATH: &str = "M -0.22 -1.05 L -0.22 1.05 M 0.22 -1.15 L 0.22 0.95 M -0.44 -0.32 L 0.44 -0.52 M -0.44 0.46 L 0.44 0.26";
pub const ACCIDENTAL_FLAT_PATH: &str = "M -0.22 -1.35 L -0.22 0.72 C 0.08 0.56 0.36 0.22 0.32 -0.10 C 0.28 -0.38 -0.02 -0.34 -0.22 -0.12";
pub const ACCIDENTAL_NATURAL_PATH: &str =
    "M -0.22 -1.12 L -0.22 0.48 L 0.22 0.26 M 0.22 1.12 L 0.22 -0.48 L -0.22 -0.26";
pub const ACCIDENTAL_DOUBLE_SHARP_PATH: &str = "M -0.38 -0.38 L 0.38 0.38 M 0.38 -0.38 L -0.38 0.38 M -0.42 -0.42 L -0.24 -0.24 M 0.24 0.24 L 0.42 0.42 M 0.42 -0.42 L 0.24 -0.24 M -0.24 0.24 L -0.42 0.42";
pub const ACCIDENTAL_DOUBLE_FLAT_PATH: &str = "M -0.42 -1.25 L -0.42 0.68 C -0.18 0.54 0.04 0.24 0.00 -0.04 C -0.02 -0.28 -0.24 -0.26 -0.42 -0.08 M 0.06 -1.25 L 0.06 0.68 C 0.30 0.54 0.52 0.24 0.48 -0.04 C 0.46 -0.28 0.24 -0.26 0.06 -0.08";

pub const DYNAMIC_P_PATH: &str = "M -0.42 -0.48 L -0.42 0.78 M -0.42 -0.30 C -0.22 -0.52 0.16 -0.48 0.18 -0.14 C 0.20 0.22 -0.18 0.34 -0.42 0.18";
pub const DYNAMIC_M_PATH: &str = "M -0.56 0.28 L -0.56 -0.42 M -0.56 -0.24 C -0.40 -0.50 -0.04 -0.48 -0.04 -0.12 L -0.04 0.28 M -0.04 -0.24 C 0.12 -0.50 0.48 -0.48 0.48 -0.12 L 0.48 0.28";
pub const DYNAMIC_F_PATH: &str = "M 0.28 -0.68 C 0.06 -0.78 -0.08 -0.58 -0.12 -0.30 L -0.26 0.62 C -0.30 0.86 -0.42 0.96 -0.58 0.88 M -0.42 -0.22 L 0.18 -0.22";
pub const DYNAMIC_S_PATH: &str = "M 0.22 -0.42 C -0.08 -0.54 -0.32 -0.36 -0.18 -0.14 C -0.04 0.06 0.30 0.12 0.18 0.38 C 0.06 0.58 -0.24 0.52 -0.36 0.36";
pub const DYNAMIC_Z_PATH: &str = "M -0.34 -0.42 L 0.32 -0.42 L -0.34 0.38 L 0.34 0.38";

pub const CRESCENDO_HAIRPIN_PATH: &str = "M 0.00 0.00 L 4.00 -0.55 M 0.00 0.00 L 4.00 0.55";
pub const DIMINUENDO_HAIRPIN_PATH: &str = "M 0.00 -0.55 L 4.00 0.00 M 0.00 0.55 L 4.00 0.00";
pub const FERMATA_PATH: &str =
    "M -0.82 0.20 C -0.62 -0.52 0.62 -0.52 0.82 0.20 M 0.00 0.02 A 0.14 0.14 0 1 0 0.00 0.03 Z";
pub const ACCENT_PATH: &str = "M -0.48 -0.24 L 0.48 0.00 L -0.48 0.24";
pub const TENUTO_PATH: &str = "M -0.46 0.00 L 0.46 0.00";
pub const STACCATO_RADIUS: f32 = 0.15;
pub const REPEAT_DOT_RADIUS: f32 = 0.18;
pub const VOLTA_BRACKET_HEIGHT: f32 = 1.4;

pub fn clef_path(clef: ClefKind) -> &'static str {
    match clef {
        ClefKind::Treble => CLEF_TREBLE_PATH,
        ClefKind::Bass => CLEF_BASS_PATH,
        ClefKind::Alto => CLEF_ALTO_PATH,
        ClefKind::Tenor => CLEF_TENOR_PATH,
    }
}

pub fn rest_path(kind: DurationKind) -> &'static str {
    match kind {
        DurationKind::Whole => REST_WHOLE_PATH,
        DurationKind::Half => REST_HALF_PATH,
        DurationKind::Quarter => REST_QUARTER_PATH,
        DurationKind::Eighth => REST_EIGHTH_PATH,
        DurationKind::Sixteenth => REST_SIXTEENTH_PATH,
        DurationKind::ThirtySecond => REST_THIRTYSECOND_PATH,
    }
}

pub fn accidental_path(kind: AccidentalKind) -> &'static str {
    match kind {
        AccidentalKind::DoubleFlat => ACCIDENTAL_DOUBLE_FLAT_PATH,
        AccidentalKind::Flat => ACCIDENTAL_FLAT_PATH,
        AccidentalKind::Natural => ACCIDENTAL_NATURAL_PATH,
        AccidentalKind::Sharp => ACCIDENTAL_SHARP_PATH,
        AccidentalKind::DoubleSharp => ACCIDENTAL_DOUBLE_SHARP_PATH,
    }
}

pub fn flag_path(kind: DurationKind, up: bool) -> Option<&'static str> {
    match (kind, up) {
        (DurationKind::Eighth, true) => Some(FLAG_EIGHTH_UP_PATH),
        (DurationKind::Eighth, false) => Some(FLAG_EIGHTH_DOWN_PATH),
        (DurationKind::Sixteenth, true) => Some(FLAG_SIXTEENTH_UP_PATH),
        (DurationKind::Sixteenth, false) => Some(FLAG_SIXTEENTH_DOWN_PATH),
        (DurationKind::ThirtySecond, true) => Some(FLAG_THIRTYSECOND_UP_PATH),
        (DurationKind::ThirtySecond, false) => Some(FLAG_THIRTYSECOND_DOWN_PATH),
        _ => None,
    }
}

pub fn dynamic_glyph_paths(marking: DynamicMarking) -> &'static [&'static str] {
    match marking {
        DynamicMarking::Pianissimo => &[DYNAMIC_P_PATH, DYNAMIC_P_PATH],
        DynamicMarking::Piano => &[DYNAMIC_P_PATH],
        DynamicMarking::MezzoPiano => &[DYNAMIC_M_PATH, DYNAMIC_P_PATH],
        DynamicMarking::MezzoForte => &[DYNAMIC_M_PATH, DYNAMIC_F_PATH],
        DynamicMarking::Forte => &[DYNAMIC_F_PATH],
        DynamicMarking::Fortissimo => &[DYNAMIC_F_PATH, DYNAMIC_F_PATH],
        DynamicMarking::Sfz => &[DYNAMIC_S_PATH, DYNAMIC_F_PATH, DYNAMIC_Z_PATH],
    }
}

pub fn jianpu_digit_path(digit: u8) -> &'static str {
    match digit {
        0 => {
            "M -0.28 -0.45 C -0.28 -0.78 0.28 -0.78 0.28 -0.45 L 0.28 0.35 C 0.28 0.68 -0.28 0.68 -0.28 0.35 Z"
        }
        1 => "M -0.14 -0.48 L 0.04 -0.68 L 0.04 0.62 M -0.20 0.62 L 0.24 0.62",
        2 => {
            "M -0.26 -0.42 C -0.26 -0.74 0.28 -0.74 0.28 -0.38 C 0.28 -0.04 -0.28 0.24 -0.28 0.62 L 0.30 0.62"
        }
        3 => {
            "M -0.24 -0.52 C -0.18 -0.74 0.26 -0.74 0.26 -0.38 C 0.26 -0.14 0.04 -0.04 -0.10 -0.04 C 0.08 -0.04 0.30 0.08 0.30 0.34 C 0.30 0.68 -0.20 0.72 -0.28 0.46"
        }
        4 => "M 0.14 0.62 L 0.14 -0.68 L -0.32 0.24 L 0.34 0.24",
        5 => {
            "M 0.24 -0.66 L -0.24 -0.66 L -0.26 -0.08 C -0.06 -0.24 0.30 -0.14 0.30 0.26 C 0.30 0.66 -0.18 0.72 -0.30 0.46"
        }
        6 => {
            "M 0.22 -0.56 C -0.08 -0.78 -0.30 -0.36 -0.28 0.20 C -0.26 0.68 0.28 0.70 0.28 0.26 C 0.28 -0.10 -0.26 -0.10 -0.28 0.20"
        }
        7 => "M -0.30 -0.66 L 0.30 -0.66 L -0.08 0.62",
        _ => {
            "M -0.28 -0.45 C -0.28 -0.78 0.28 -0.78 0.28 -0.45 L 0.28 0.35 C 0.28 0.68 -0.28 0.68 -0.28 0.35 Z"
        }
    }
}

pub fn jianpu_degree_from_midi(
    midi: u8,
    tonic_pitch_class: u8,
) -> (u8, Option<AccidentalKind>, i8) {
    let base_c4 = 60i16 + i16::from(tonic_pitch_class % 12);
    let rel = i16::from(midi) - base_c4;
    let octave_dots = rel.div_euclid(12).clamp(-2, 2) as i8;
    let semi = rel.rem_euclid(12) as u8;
    let (numeral, accidental) = match semi {
        0 => (1, None),
        1 => (1, Some(AccidentalKind::Sharp)),
        2 => (2, None),
        3 => (2, Some(AccidentalKind::Sharp)),
        4 => (3, None),
        5 => (4, None),
        6 => (4, Some(AccidentalKind::Sharp)),
        7 => (5, None),
        8 => (5, Some(AccidentalKind::Sharp)),
        9 => (6, None),
        10 => (6, Some(AccidentalKind::Sharp)),
        _ => (7, None),
    };
    (numeral, accidental, octave_dots)
}

pub fn jianpu_dash_count(kind: DurationKind) -> u8 {
    match kind {
        DurationKind::Whole => 3,
        DurationKind::Half => 1,
        _ => 0,
    }
}

pub fn jianpu_underline_count(kind: DurationKind) -> u8 {
    match kind {
        DurationKind::Eighth => 1,
        DurationKind::Sixteenth => 2,
        DurationKind::ThirtySecond => 3,
        _ => 0,
    }
}
