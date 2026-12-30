use crate::notation_layout::input_contract::{
    ClefKind, ClefPolicy, DurationKind, SpelledPitch, TupletGroup,
};

pub const STAFF_SPACE: f32 = 1.0;
pub const MM_PER_STAFF_SPACE: f32 = 1.75;
pub const STAFF_HEIGHT: f32 = 4.0;
pub const STAFF_MIDDLE_LINE_Y: f32 = 2.0;

pub const NOTEHEAD_WIDTH: f32 = 1.18;
pub const NOTEHEAD_HEIGHT: f32 = 1.0;
pub const WHOLE_NOTEHEAD_WIDTH: f32 = 1.5;

pub const STEM_BASE_LENGTH: f32 = 3.5;
pub const STEM_MIN_LENGTH: f32 = 2.5;
pub const STEM_THICKNESS: f32 = 0.12;

pub const STAFF_LINE_THICKNESS: f32 = 0.13;
pub const BEAM_THICKNESS: f32 = 0.5;
pub const BEAM_GAP: f32 = 0.25;
pub const BARLINE_THICKNESS: f32 = 0.16;
pub const LEDGER_LINE_WIDTH: f32 = 1.8;
pub const LEDGER_LINE_THICKNESS: f32 = 0.16;

pub const SECOND_INTERVAL_OFFSET: f32 = 1.18;
pub const ACCIDENTAL_WIDTH: f32 = 0.9;
pub const ACCIDENTAL_HEIGHT: f32 = 2.2;
pub const ACCIDENTAL_COLUMN_STEP: f32 = 1.05;
pub const ACCIDENTAL_NOTE_GAP: f32 = 0.25;

pub const VOICE_COLLISION_OFFSET: f32 = 1.2;

pub const DOT_RADIUS: f32 = 0.2;
pub const DOT_OFFSET_X: f32 = 0.72;
pub const DOT_STEP_X: f32 = 0.52;

pub const LYRIC_MIN_GAP: f32 = 0.25;
pub const LYRIC_HEIGHT: f32 = 1.6;
pub const LYRIC_BASELINE_OFFSET: f32 = 3.2;

pub const CHORD_MIN_VERTICAL_GAP: f32 = 1.2;
pub const CHORD_PREFERRED_VERTICAL_GAP: f32 = 1.5;
pub const CHORD_HEIGHT: f32 = 1.6;
pub const CHORD_HORIZONTAL_GAP: f32 = 0.4;

pub const MAX_BEAM_SLOPE: f32 = 0.25;
pub const LAST_SYSTEM_JUSTIFY_THRESHOLD: f32 = 0.60;

pub const MEASURE_PAD_LEFT: f32 = 1.2;
pub const MEASURE_PAD_RIGHT: f32 = 1.0;
pub const CLEF_WIDTH: f32 = 3.2;
pub const KEY_SIG_STEP_WIDTH: f32 = 0.95;
pub const TIME_SIG_WIDTH: f32 = 2.2;

pub const REST_WIDTH: f32 = 1.0;
pub const REST_HEIGHT: f32 = 2.0;

pub fn diatonic_step(pitch: SpelledPitch) -> i32 {
    i32::from(pitch.octave) * 7 + pitch.letter.diatonic_index()
}

pub fn clef_top_line_step(clef: ClefKind) -> i32 {
    match clef {
        ClefKind::Treble => 38,
        ClefKind::Bass => 26,
        ClefKind::Alto => 32,
        ClefKind::Tenor => 30,
    }
}

pub fn pitch_to_staff_y(pitch: SpelledPitch, clef: ClefKind) -> f32 {
    let top_step = clef_top_line_step(clef);
    let step = diatonic_step(pitch);
    (top_step - step) as f32 * 0.5
}

pub fn resolve_staff_for_pitch(pitch: SpelledPitch, policy: ClefPolicy) -> (u8, ClefKind) {
    match policy {
        ClefPolicy::Treble => (0, ClefKind::Treble),
        ClefPolicy::Bass => (0, ClefKind::Bass),
        ClefPolicy::Alto => (0, ClefKind::Alto),
        ClefPolicy::Tenor => (0, ClefKind::Tenor),
        ClefPolicy::GrandStaff { split_pitch } => {
            if pitch.written_midi >= split_pitch {
                (0, ClefKind::Treble)
            } else {
                (1, ClefKind::Bass)
            }
        }
    }
}

pub fn staff_defs_for_policy(policy: ClefPolicy) -> Vec<(u8, ClefKind)> {
    match policy {
        ClefPolicy::Treble => vec![(0, ClefKind::Treble)],
        ClefPolicy::Bass => vec![(0, ClefKind::Bass)],
        ClefPolicy::Alto => vec![(0, ClefKind::Alto)],
        ClefPolicy::Tenor => vec![(0, ClefKind::Tenor)],
        ClefPolicy::GrandStaff { .. } => vec![(0, ClefKind::Treble), (1, ClefKind::Bass)],
    }
}

pub fn duration_quarters(kind: DurationKind, dots: u8, tuplet: Option<TupletGroup>) -> f64 {
    let base = kind.base_quarters();
    let dotted = match dots {
        0 => base,
        1 => base * 1.5,
        _ => base * 1.75,
    };
    match tuplet {
        Some(t) if t.actual > 0 && t.normal > 0 => {
            dotted * (f64::from(t.normal) / f64::from(t.actual))
        }
        _ => dotted,
    }
}

pub fn is_on_staff_line(staff_y: f32) -> bool {
    let doubled = (staff_y * 2.0).round() as i32;
    doubled.rem_euclid(2) == 0
}

pub fn estimate_text_width_sp(text: &str, ascii_char_width: f32, cjk_char_width: f32) -> f32 {
    text.chars()
        .map(|c| {
            if c.is_ascii() {
                ascii_char_width
            } else {
                cjk_char_width
            }
        })
        .sum()
}
