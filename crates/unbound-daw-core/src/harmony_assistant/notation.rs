use crate::midi_fx::PitchClass;

use super::types::{AccidentalPreference, ChordQuality, HarmonyChord, KeyMode, KeySignature};

pub const fn format_pitch_class(pc: PitchClass, preference: AccidentalPreference) -> &'static str {
    match preference {
        AccidentalPreference::Sharp => match pc {
            PitchClass::C => "C",
            PitchClass::CSharp => "C#",
            PitchClass::D => "D",
            PitchClass::DSharp => "D#",
            PitchClass::E => "E",
            PitchClass::F => "F",
            PitchClass::FSharp => "F#",
            PitchClass::G => "G",
            PitchClass::GSharp => "G#",
            PitchClass::A => "A",
            PitchClass::ASharp => "A#",
            PitchClass::B => "B",
        },
        AccidentalPreference::Flat => match pc {
            PitchClass::C => "C",
            PitchClass::CSharp => "Db",
            PitchClass::D => "D",
            PitchClass::DSharp => "Eb",
            PitchClass::E => "E",
            PitchClass::F => "F",
            PitchClass::FSharp => "Gb",
            PitchClass::G => "G",
            PitchClass::GSharp => "Ab",
            PitchClass::A => "A",
            PitchClass::ASharp => "Bb",
            PitchClass::B => "B",
        },
        AccidentalPreference::Auto => match pc {
            PitchClass::C => "C",
            PitchClass::CSharp => "C#",
            PitchClass::D => "D",
            PitchClass::DSharp => "Eb",
            PitchClass::E => "E",
            PitchClass::F => "F",
            PitchClass::FSharp => "F#",
            PitchClass::G => "G",
            PitchClass::GSharp => "Ab",
            PitchClass::A => "A",
            PitchClass::ASharp => "Bb",
            PitchClass::B => "B",
        },
    }
}

pub const fn quality_symbol(quality: ChordQuality) -> &'static str {
    match quality {
        ChordQuality::Major => "",
        ChordQuality::Minor => "m",
        ChordQuality::Augmented => "aug",
        ChordQuality::Diminished => "dim",
        ChordQuality::Sus2 => "sus2",
        ChordQuality::Sus4 => "sus4",
        ChordQuality::Major7 => "maj7",
        ChordQuality::Minor7 => "m7",
        ChordQuality::Dominant7 => "7",
        ChordQuality::HalfDiminished7 => "m7b5",
        ChordQuality::Ninth => "9",
    }
}

pub fn format_chord_symbol(chord: &HarmonyChord, preference: AccidentalPreference) -> String {
    let mut out = String::new();
    out.push_str(format_pitch_class(chord.root, preference));
    out.push_str(quality_symbol(chord.quality));

    if !chord.tensions.is_empty() {
        let mut sorted = chord.tensions.clone();
        sorted.sort();
        sorted.dedup();
        out.push('(');
        for (idx, tension) in sorted.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str(tension.symbol());
        }
        out.push(')');
    }

    if let Some(bass) = chord.slash_bass {
        if bass != chord.root {
            out.push('/');
            out.push_str(format_pitch_class(bass, preference));
        }
    } else if chord.inversion > 0 {
        let bass = chord.effective_bass();
        if bass != chord.root {
            out.push('/');
            out.push_str(format_pitch_class(bass, preference));
        }
    }

    out
}

pub fn format_chord_zh(chord: &HarmonyChord, preference: AccidentalPreference) -> String {
    let mut out = String::new();
    out.push_str(format_pitch_class(chord.root, preference));
    out.push(' ');
    out.push_str(chord.quality.zh_name());

    if !chord.tensions.is_empty() {
        let mut sorted = chord.tensions.clone();
        sorted.sort();
        sorted.dedup();
        out.push('（');
        for (idx, tension) in sorted.iter().enumerate() {
            if idx > 0 {
                out.push('、');
            }
            out.push_str(tension.zh_name());
        }
        out.push('）');
    }

    if let Some(bass) = chord.slash_bass {
        if bass != chord.root {
            out.push_str("（低音 ");
            out.push_str(format_pitch_class(bass, preference));
            out.push('）');
        }
    } else if chord.inversion > 0 {
        let bass = chord.effective_bass();
        let inv_label = match chord.inversion {
            1 => "第一转位",
            2 => "第二转位",
            _ => "第三转位",
        };
        out.push('（');
        out.push_str(inv_label);
        out.push_str("，低音 ");
        out.push_str(format_pitch_class(bass, preference));
        out.push('）');
    }

    out
}

pub fn format_key_zh(key: KeySignature, preference: AccidentalPreference) -> String {
    format!(
        "{} {}",
        format_pitch_class(key.tonic, preference),
        key.mode.zh_name()
    )
}

pub fn format_roman_numeral(chord: &HarmonyChord, key: KeySignature) -> String {
    let interval = (chord.root.semitone() + 12 - key.tonic.semitone()) % 12;

    if let Some(target_label) = secondary_dominant_target(interval, chord.quality, key.mode) {
        let suffix = match chord.quality {
            ChordQuality::Dominant7 => "7",
            ChordQuality::Ninth => "9",
            _ => "",
        };
        return format!("V{suffix}/{target_label}");
    }

    let is_minor_family = matches!(
        chord.quality,
        ChordQuality::Minor
            | ChordQuality::Minor7
            | ChordQuality::Diminished
            | ChordQuality::HalfDiminished7
    );

    let (accidental, upper_degree, lower_degree) = match interval {
        0 => ("", "I", "i"),
        1 => ("b", "II", "ii"),
        2 => ("", "II", "ii"),
        3 => match key.mode {
            KeyMode::NaturalMinor | KeyMode::HarmonicMinor | KeyMode::Dorian => ("", "III", "iii"),
            KeyMode::Major | KeyMode::Mixolydian => ("b", "III", "iii"),
        },
        4 => ("", "III", "iii"),
        5 => ("", "IV", "iv"),
        6 => ("#", "IV", "iv"),
        7 => ("", "V", "v"),
        8 => match key.mode {
            KeyMode::NaturalMinor | KeyMode::HarmonicMinor => ("", "VI", "vi"),
            KeyMode::Major | KeyMode::Dorian | KeyMode::Mixolydian => ("b", "VI", "vi"),
        },
        9 => ("", "VI", "vi"),
        10 => match key.mode {
            KeyMode::NaturalMinor | KeyMode::Dorian | KeyMode::Mixolydian => ("", "VII", "vii"),
            KeyMode::Major | KeyMode::HarmonicMinor => ("b", "VII", "vii"),
        },
        _ => ("", "VII", "vii"),
    };

    let base = if is_minor_family {
        lower_degree
    } else {
        upper_degree
    };

    let suffix = match chord.quality {
        ChordQuality::Major | ChordQuality::Minor => "",
        ChordQuality::Augmented => "+",
        ChordQuality::Diminished => "°",
        ChordQuality::Sus2 => "sus2",
        ChordQuality::Sus4 => "sus4",
        ChordQuality::Major7 => "maj7",
        ChordQuality::Minor7 => "7",
        ChordQuality::Dominant7 => "7",
        ChordQuality::HalfDiminished7 => "ø7",
        ChordQuality::Ninth => "9",
    };

    format!("{accidental}{base}{suffix}")
}

const fn secondary_dominant_target(
    interval: u8,
    quality: ChordQuality,
    mode: KeyMode,
) -> Option<&'static str> {
    let is_dom_extension = matches!(quality, ChordQuality::Dominant7 | ChordQuality::Ninth);
    let is_major_or_dom = is_dom_extension || matches!(quality, ChordQuality::Major);
    if !is_major_or_dom {
        return None;
    }

    match mode {
        KeyMode::Major => match interval {
            9 => Some("ii"),
            11 => Some("iii"),
            0 if is_dom_extension => Some("IV"),
            2 => Some("V"),
            4 => Some("vi"),
            _ => None,
        },
        KeyMode::NaturalMinor | KeyMode::HarmonicMinor => match interval {
            10 if is_dom_extension => Some("III"),
            0 if is_dom_extension => Some("iv"),
            2 => Some("V"),
            3 if is_dom_extension => Some("VI"),
            _ => None,
        },
        KeyMode::Dorian | KeyMode::Mixolydian => match interval {
            2 => Some("V"),
            9 => Some("ii"),
            _ => None,
        },
    }
}
