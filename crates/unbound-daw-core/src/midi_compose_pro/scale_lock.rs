use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::id::NoteId;
use crate::model::{MidiClip, MidiNote, MidiPitch};

pub const MIDI_PITCH_COUNT: usize = 128;
pub const MIDI_MIN_PITCH: u8 = 0;
pub const MIDI_MAX_PITCH: u8 = 127;
pub const SEMITONES_PER_OCTAVE: u8 = 12;
pub const DEFAULT_CUSTOM_SCALE_MASK: u16 = 0b0000_1010_1011_0101;
pub const FULL_CHROMATIC_MASK: u16 = 0b0000_1111_1111_1111;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleKind {
    Chromatic,
    #[default]
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    PentatonicMajor,
    PentatonicMinor,
    Blues,
    WholeTone,
    DiminishedHalfWhole,
    DiminishedWholeHalf,
    HarmonicMajor,
    DoubleHarmonic,
    PhrygianDominant,
    LydianDominant,
    HungarianMinor,
    Hirajoshi,
    InSen,
    ChineseGong,
    Custom(u16),
}

impl ScaleKind {
    pub const BUILTIN_ALL: [Self; 24] = [
        Self::Chromatic,
        Self::Major,
        Self::NaturalMinor,
        Self::HarmonicMinor,
        Self::MelodicMinor,
        Self::Dorian,
        Self::Phrygian,
        Self::Lydian,
        Self::Mixolydian,
        Self::Locrian,
        Self::PentatonicMajor,
        Self::PentatonicMinor,
        Self::Blues,
        Self::WholeTone,
        Self::DiminishedHalfWhole,
        Self::DiminishedWholeHalf,
        Self::HarmonicMajor,
        Self::DoubleHarmonic,
        Self::PhrygianDominant,
        Self::LydianDominant,
        Self::HungarianMinor,
        Self::Hirajoshi,
        Self::InSen,
        Self::ChineseGong,
    ];

    pub const fn sanitize_custom_mask(mask: u16) -> u16 {
        (mask & FULL_CHROMATIC_MASK) | 0x0001
    }

    pub const fn custom(mask: u16) -> Self {
        Self::Custom(Self::sanitize_custom_mask(mask))
    }

    pub const fn bitmask(self) -> u16 {
        match self {
            Self::Chromatic => 0b1111_1111_1111,
            Self::Major => 0b1010_1011_0101,
            Self::NaturalMinor => 0b0101_1010_1101,
            Self::HarmonicMinor => 0b1001_1010_1101,
            Self::MelodicMinor => 0b1010_1010_1101,
            Self::Dorian => 0b0110_1010_1101,
            Self::Phrygian => 0b0101_1010_1011,
            Self::Lydian => 0b1010_1101_0101,
            Self::Mixolydian => 0b0110_1011_0101,
            Self::Locrian => 0b0101_0110_1011,
            Self::PentatonicMajor => 0b0010_1001_0101,
            Self::PentatonicMinor => 0b0100_1010_1001,
            Self::Blues => 0b0100_1110_1001,
            Self::WholeTone => 0b0101_0101_0101,
            Self::DiminishedHalfWhole => 0b0110_1101_1011,
            Self::DiminishedWholeHalf => 0b1011_0110_1101,
            Self::HarmonicMajor => 0b1001_1011_0101,
            Self::DoubleHarmonic => 0b1001_1011_0011,
            Self::PhrygianDominant => 0b0101_1011_0011,
            Self::LydianDominant => 0b0110_1101_0101,
            Self::HungarianMinor => 0b1001_1100_1101,
            Self::Hirajoshi => 0b0001_1000_1101,
            Self::InSen => 0b0100_1010_0011,
            Self::ChineseGong => 0b0010_1001_0101,
            Self::Custom(mask) => Self::sanitize_custom_mask(mask),
        }
    }

    pub fn intervals(self) -> Vec<u8> {
        let mask = self.bitmask();
        let mut out = Vec::with_capacity(SEMITONES_PER_OCTAVE as usize);
        for pc in 0..SEMITONES_PER_OCTAVE {
            if (mask & (1u16 << pc)) != 0 {
                out.push(pc);
            }
        }
        out
    }

    pub const fn degree_count(self) -> u32 {
        self.bitmask().count_ones()
    }

    pub fn next_builtin(self) -> Self {
        match Self::BUILTIN_ALL.iter().position(|&item| item == self) {
            Some(idx) => Self::BUILTIN_ALL[(idx + 1) % Self::BUILTIN_ALL.len()],
            None => Self::Major,
        }
    }

    pub fn prev_builtin(self) -> Self {
        match Self::BUILTIN_ALL.iter().position(|&item| item == self) {
            Some(idx) => {
                Self::BUILTIN_ALL[(idx + Self::BUILTIN_ALL.len() - 1) % Self::BUILTIN_ALL.len()]
            }
            None => Self::Major,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleLockMode {
    Off,
    #[default]
    HighlightOnly,
    SnapToScale,
    FoldInScale,
}

impl ScaleLockMode {
    pub const ALL: [Self; 4] = [
        Self::Off,
        Self::HighlightOnly,
        Self::SnapToScale,
        Self::FoldInScale,
    ];

    pub const fn enforces_in_scale_input(self) -> bool {
        matches!(self, Self::SnapToScale | Self::FoldInScale)
    }

    pub const fn folds_out_of_scale_rows(self) -> bool {
        matches!(self, Self::FoldInScale)
    }

    pub const fn highlights_in_scale_rows(self) -> bool {
        !matches!(self, Self::Off)
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::HighlightOnly,
            Self::HighlightOnly => Self::SnapToScale,
            Self::SnapToScale => Self::FoldInScale,
            Self::FoldInScale => Self::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForceScaleDirection {
    #[default]
    Nearest,
    Up,
    Down,
}

impl ForceScaleDirection {
    pub const ALL: [Self; 3] = [Self::Nearest, Self::Up, Self::Down];

    pub const fn next(self) -> Self {
        match self {
            Self::Nearest => Self::Up,
            Self::Up => Self::Down,
            Self::Down => Self::Nearest,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ScaleLockConfig {
    pub root_pc: u8,
    pub scale: ScaleKind,
    pub mode: ScaleLockMode,
    pub preserve_out_of_scale_notes: bool,
}

impl Default for ScaleLockConfig {
    fn default() -> Self {
        Self {
            root_pc: 0,
            scale: ScaleKind::Major,
            mode: ScaleLockMode::HighlightOnly,
            preserve_out_of_scale_notes: false,
        }
    }
}

impl ScaleLockConfig {
    pub const fn new(root_pc: u8, scale: ScaleKind, mode: ScaleLockMode) -> Self {
        Self {
            root_pc: root_pc % SEMITONES_PER_OCTAVE,
            scale,
            mode,
            preserve_out_of_scale_notes: false,
        }
    }

    pub const fn normalized_root(self) -> u8 {
        self.root_pc % SEMITONES_PER_OCTAVE
    }

    pub const fn is_pitch_in_scale(self, pitch: u8) -> bool {
        let rel = (pitch + SEMITONES_PER_OCTAVE - self.normalized_root()) % SEMITONES_PER_OCTAVE;
        (self.scale.bitmask() & (1u16 << rel)) != 0
    }

    pub const fn is_root_pitch(self, pitch: u8) -> bool {
        (pitch % SEMITONES_PER_OCTAVE) == self.normalized_root()
    }

    pub fn snap_pitch(self, pitch: u8, direction: ForceScaleDirection) -> u8 {
        let clamped = pitch.min(MIDI_MAX_PITCH);
        if self.is_pitch_in_scale(clamped) {
            return clamped;
        }
        match direction {
            ForceScaleDirection::Up => {
                for delta in 1..=SEMITONES_PER_OCTAVE {
                    if let Some(up) = clamped.checked_add(delta)
                        && up <= MIDI_MAX_PITCH
                        && self.is_pitch_in_scale(up)
                    {
                        return up;
                    }
                }
                for delta in 1..=SEMITONES_PER_OCTAVE {
                    if let Some(down) = clamped.checked_sub(delta)
                        && self.is_pitch_in_scale(down)
                    {
                        return down;
                    }
                }
                clamped
            }
            ForceScaleDirection::Down => {
                for delta in 1..=SEMITONES_PER_OCTAVE {
                    if let Some(down) = clamped.checked_sub(delta)
                        && self.is_pitch_in_scale(down)
                    {
                        return down;
                    }
                }
                for delta in 1..=SEMITONES_PER_OCTAVE {
                    if let Some(up) = clamped.checked_add(delta)
                        && up <= MIDI_MAX_PITCH
                        && self.is_pitch_in_scale(up)
                    {
                        return up;
                    }
                }
                clamped
            }
            ForceScaleDirection::Nearest => {
                for delta in 1..=SEMITONES_PER_OCTAVE {
                    let down = clamped
                        .checked_sub(delta)
                        .filter(|&p| self.is_pitch_in_scale(p));
                    let up = clamped
                        .checked_add(delta)
                        .filter(|&p| p <= MIDI_MAX_PITCH && self.is_pitch_in_scale(p));
                    match (down, up) {
                        (Some(d), Some(_)) => return d,
                        (Some(d), None) => return d,
                        (None, Some(u)) => return u,
                        (None, None) => {}
                    }
                }
                clamped
            }
        }
    }

    pub fn constrain_input_pitch(self, pitch: u8, direction: ForceScaleDirection) -> u8 {
        let clamped = pitch.min(MIDI_MAX_PITCH);
        if self.mode.enforces_in_scale_input() {
            self.snap_pitch(clamped, direction)
        } else {
            clamped
        }
    }

    pub fn step_pitch_in_scale(self, pitch: u8, degree_delta: i16) -> u8 {
        let base = if self.mode.enforces_in_scale_input() {
            self.snap_pitch(pitch, ForceScaleDirection::Nearest)
        } else {
            pitch.min(MIDI_MAX_PITCH)
        };
        if degree_delta == 0 {
            return base;
        }
        if !self.mode.enforces_in_scale_input() {
            let shifted = i32::from(base) + i32::from(degree_delta);
            return shifted.clamp(i32::from(MIDI_MIN_PITCH), i32::from(MIDI_MAX_PITCH)) as u8;
        }
        let mut current = base;
        let step_count = degree_delta.unsigned_abs();
        if degree_delta > 0 {
            for _ in 0..step_count {
                let mut next_pitch = current;
                let mut candidate = current.saturating_add(1);
                while candidate <= MIDI_MAX_PITCH {
                    if self.is_pitch_in_scale(candidate) {
                        next_pitch = candidate;
                        break;
                    }
                    if candidate == MIDI_MAX_PITCH {
                        break;
                    }
                    candidate += 1;
                }
                current = next_pitch;
            }
        } else {
            for _ in 0..step_count {
                let mut next_pitch = current;
                let mut candidate = current;
                while candidate > MIDI_MIN_PITCH {
                    candidate -= 1;
                    if self.is_pitch_in_scale(candidate) {
                        next_pitch = candidate;
                        break;
                    }
                }
                current = next_pitch;
            }
        }
        current
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleFoldRow {
    pub row_index: usize,
    pub pitch: u8,
    pub in_scale: bool,
    pub is_root: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleFoldProjection {
    rows: Vec<ScaleFoldRow>,
    pitch_to_row: [Option<usize>; MIDI_PITCH_COUNT],
}

impl ScaleFoldProjection {
    pub fn build(config: ScaleLockConfig, extra_visible_pitches: &BTreeSet<u8>) -> Self {
        let mut rows = Vec::with_capacity(MIDI_PITCH_COUNT);
        let mut pitch_to_row = [None; MIDI_PITCH_COUNT];
        let fold = config.mode.folds_out_of_scale_rows();

        for pitch in (MIDI_MIN_PITCH..=MIDI_MAX_PITCH).rev() {
            let in_scale = config.is_pitch_in_scale(pitch);
            let keep = !fold
                || in_scale
                || (config.preserve_out_of_scale_notes && extra_visible_pitches.contains(&pitch));
            if !keep {
                continue;
            }
            let row_index = rows.len();
            pitch_to_row[usize::from(pitch)] = Some(row_index);
            rows.push(ScaleFoldRow {
                row_index,
                pitch,
                in_scale,
                is_root: config.is_root_pitch(pitch),
            });
        }

        Self { rows, pitch_to_row }
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn rows(&self) -> &[ScaleFoldRow] {
        &self.rows
    }

    pub fn row_for_pitch(&self, pitch: u8) -> Option<usize> {
        self.pitch_to_row.get(usize::from(pitch)).copied().flatten()
    }

    pub fn pitch_for_row(&self, row_index: usize) -> Option<u8> {
        self.rows.get(row_index).map(|row| row.pitch)
    }

    pub fn nearest_visible_pitch(&self, pitch: u8) -> Option<u8> {
        if self.row_for_pitch(pitch).is_some() {
            return Some(pitch);
        }
        self.rows
            .iter()
            .min_by_key(|row| (row.pitch.abs_diff(pitch), row.pitch))
            .map(|row| row.pitch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ForceToScaleConfig {
    pub scale_lock: ScaleLockConfig,
    pub direction: ForceScaleDirection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForceToScalePlan {
    pub updated_notes: Vec<MidiNote>,
    pub unchanged_count: usize,
}

pub fn plan_force_to_scale(
    clip: &MidiClip,
    selected_notes: &BTreeSet<NoteId>,
    config: ForceToScaleConfig,
) -> ForceToScalePlan {
    let apply_all = selected_notes.is_empty();
    let mut updated_notes = Vec::new();
    let mut unchanged_count = 0usize;

    for (note_id, note) in &clip.notes {
        if !apply_all && !selected_notes.contains(note_id) {
            continue;
        }
        let target_pitch = config
            .scale_lock
            .snap_pitch(note.pitch.get(), config.direction);
        if target_pitch == note.pitch.get() {
            unchanged_count += 1;
            continue;
        }
        if let Ok(new_pitch) = MidiPitch::new(target_pitch) {
            let mut next_note = note.clone();
            next_note.pitch = new_pitch;
            updated_notes.push(next_note);
        }
    }

    ForceToScalePlan {
        updated_notes,
        unchanged_count,
    }
}
