use super::ast::{
    AccidentalKind, DurationKind, JianpuDegree, JianpuMode, KeySignature, PitchLetter,
};

pub fn duration_to_jianpu_rhythm(duration_kind: DurationKind, dots: u8) -> (u8, u8, u8) {
    let clamped_dots = dots.min(2);
    match duration_kind {
        DurationKind::Whole => (0, 3, clamped_dots),
        DurationKind::Half => (0, 1, clamped_dots),
        DurationKind::Quarter => (0, 0, clamped_dots),
        DurationKind::Eighth => (1, 0, clamped_dots),
        DurationKind::Sixteenth => (2, 0, clamped_dots),
        DurationKind::ThirtySecond => (3, 0, clamped_dots),
    }
}

pub fn map_to_jianpu(
    midi: u8,
    letter: PitchLetter,
    accidental: AccidentalKind,
    key: KeySignature,
    mode: JianpuMode,
    duration_kind: DurationKind,
    dots: u8,
) -> JianpuDegree {
    let (underline_count, dash_count, dot_count) = duration_to_jianpu_rhythm(duration_kind, dots);
    match mode {
        JianpuMode::FixedDo => {
            let numeral = (letter.diatonic_index() as u8) + 1;
            let octave_dots = (i16::from(midi) / 12 - 5).clamp(-2, 2) as i8;
            let acc_opt = match accidental {
                AccidentalKind::Natural => None,
                other => Some(other),
            };
            JianpuDegree {
                numeral,
                accidental: acc_opt,
                octave_dots,
                underline_count,
                dash_count,
                dot_count,
            }
        }
        JianpuMode::MovableDo => {
            let tonic_pc = i16::from(key.tonic_pitch_class());
            let tonic_midi_ref = 60_i16 + tonic_pc;
            let rel = i16::from(midi) - tonic_midi_ref;
            let octave_dots = (rel.div_euclid(12)).clamp(-2, 2) as i8;
            let pc_in_key = rel.rem_euclid(12) as u8;
            let (numeral, acc_opt) = match key.mode {
                super::ast::ScaleMode::Major => match pc_in_key {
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
                },
                super::ast::ScaleMode::Minor => match pc_in_key {
                    0 => (6, None),
                    1 => (6, Some(AccidentalKind::Sharp)),
                    2 => (7, None),
                    3 => (1, None),
                    4 => (1, Some(AccidentalKind::Sharp)),
                    5 => (2, None),
                    6 => (2, Some(AccidentalKind::Sharp)),
                    7 => (3, None),
                    8 => (4, None),
                    9 => (4, Some(AccidentalKind::Sharp)),
                    10 => (5, None),
                    _ => (5, Some(AccidentalKind::Sharp)),
                },
            };
            let adjusted_octave =
                if matches!(key.mode, super::ast::ScaleMode::Minor) && pc_in_key >= 3 {
                    (octave_dots + 1).clamp(-2, 2)
                } else {
                    octave_dots
                };
            JianpuDegree {
                numeral,
                accidental: acc_opt,
                octave_dots: adjusted_octave,
                underline_count,
                dash_count,
                dot_count,
            }
        }
    }
}
