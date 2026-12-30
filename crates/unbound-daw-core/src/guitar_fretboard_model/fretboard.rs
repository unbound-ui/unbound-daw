use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::GuitarModelError;
use super::tuning::{FretPosition, StringTuningProfile};

const SHARP_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

const FLAT_NAMES: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];

const SCALE_DEGREE_LABELS: [&str; 12] = [
    "1", "b2", "2", "b3", "3", "4", "b5", "5", "b6", "6", "b7", "7",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EnharmonicSpelling {
    Sharp,
    Flat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ScaleType {
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    MajorPentatonic,
    MinorPentatonic,
    Blues,
    Chromatic,
}

impl ScaleType {
    pub const fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 2, 4, 5, 7, 9, 11],
            Self::NaturalMinor => &[0, 2, 3, 5, 7, 8, 10],
            Self::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Self::MelodicMinor => &[0, 2, 3, 5, 7, 9, 11],
            Self::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Self::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            Self::Lydian => &[0, 2, 4, 6, 7, 9, 11],
            Self::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            Self::Locrian => &[0, 1, 3, 5, 6, 8, 10],
            Self::MajorPentatonic => &[0, 2, 4, 7, 9],
            Self::MinorPentatonic => &[0, 3, 5, 7, 10],
            Self::Blues => &[0, 3, 5, 6, 7, 10],
            Self::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        }
    }

    pub const fn pitch_class_mask(self, root_pitch_class: u8) -> u16 {
        let root = root_pitch_class % 12;
        let intervals = self.intervals();
        let mut mask = 0u16;
        let mut idx = 0usize;
        while idx < intervals.len() {
            let pc = (root + intervals[idx]) % 12;
            mask |= 1u16 << pc;
            idx += 1;
        }
        mask
    }
}

pub const fn pitch_class_name(pitch_class: u8, spelling: EnharmonicSpelling) -> &'static str {
    let idx = (pitch_class % 12) as usize;
    match spelling {
        EnharmonicSpelling::Sharp => SHARP_NAMES[idx],
        EnharmonicSpelling::Flat => FLAT_NAMES[idx],
    }
}

pub fn midi_note_name(midi_pitch: u8, spelling: EnharmonicSpelling) -> String {
    let pc = midi_pitch % 12;
    let octave = i16::from(midi_pitch / 12) - 1;
    format!("{}{}", pitch_class_name(pc, spelling), octave)
}

pub const fn scale_degree_label(semitone_from_root: u8) -> &'static str {
    SCALE_DEGREE_LABELS[(semitone_from_root % 12) as usize]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FretboardCell {
    pub position: FretPosition,
    pub midi_pitch: u8,
    pub pitch_class: u8,
    pub octave: i8,
    pub note_name_sharp: String,
    pub note_name_flat: String,
    pub semitone_from_root: u8,
    pub degree_label: String,
    pub is_root: bool,
    pub is_open_effective: bool,
    pub is_in_scale: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FretboardMatrix {
    pub tuning: StringTuningProfile,
    pub root_pitch_class: u8,
    pub scale_mask: u16,
    pub cells: BTreeMap<FretPosition, FretboardCell>,
}

impl FretboardMatrix {
    pub fn build(
        tuning: &StringTuningProfile,
        root_pitch_class: u8,
        scale_mask: u16,
    ) -> Result<Self, GuitarModelError> {
        tuning.validate()?;
        if root_pitch_class >= 12 {
            return Err(GuitarModelError::InvalidRootPitchClass { root_pitch_class });
        }
        let mut cells = BTreeMap::new();
        for s_idx in 0..tuning.string_count() {
            let Ok(string_index) = u8::try_from(s_idx) else {
                continue;
            };
            for fret in 0..=tuning.fret_count {
                let pos = FretPosition { string_index, fret };
                let Some(midi_pitch) = tuning.pitch_at(pos) else {
                    continue;
                };
                if fret > 0 && fret == tuning.capo_fret {
                    continue;
                }
                let pitch_class = midi_pitch % 12;
                let octave = (midi_pitch / 12) as i8 - 1;
                let semitone_from_root = (pitch_class + 12 - root_pitch_class) % 12;
                let is_in_scale = (scale_mask & (1u16 << pitch_class)) != 0;
                let cell = FretboardCell {
                    position: pos,
                    midi_pitch,
                    pitch_class,
                    octave,
                    note_name_sharp: midi_note_name(midi_pitch, EnharmonicSpelling::Sharp),
                    note_name_flat: midi_note_name(midi_pitch, EnharmonicSpelling::Flat),
                    semitone_from_root,
                    degree_label: scale_degree_label(semitone_from_root).to_string(),
                    is_root: pitch_class == root_pitch_class,
                    is_open_effective: fret == 0,
                    is_in_scale,
                };
                cells.insert(pos, cell);
            }
        }
        Ok(Self {
            tuning: tuning.clone(),
            root_pitch_class,
            scale_mask,
            cells,
        })
    }

    pub fn build_with_scale(
        tuning: &StringTuningProfile,
        root_pitch_class: u8,
        scale: ScaleType,
    ) -> Result<Self, GuitarModelError> {
        if root_pitch_class >= 12 {
            return Err(GuitarModelError::InvalidRootPitchClass { root_pitch_class });
        }
        Self::build(
            tuning,
            root_pitch_class,
            scale.pitch_class_mask(root_pitch_class),
        )
    }

    pub fn cell(&self, pos: FretPosition) -> Option<&FretboardCell> {
        self.cells.get(&pos)
    }

    pub fn positions_for_pitch(&self, midi_pitch: u8) -> Vec<FretPosition> {
        self.cells
            .values()
            .filter(|cell| cell.midi_pitch == midi_pitch)
            .map(|cell| cell.position)
            .collect()
    }

    pub fn positions_for_pitch_class(&self, pitch_class: u8) -> Vec<FretPosition> {
        let target = pitch_class % 12;
        self.cells
            .values()
            .filter(|cell| cell.pitch_class == target)
            .map(|cell| cell.position)
            .collect()
    }

    pub fn scale_heatmap(&self) -> BTreeMap<FretPosition, f32> {
        let mut weights = BTreeMap::new();
        for (&pos, cell) in &self.cells {
            let weight = if !cell.is_in_scale {
                0.0
            } else if cell.is_root {
                1.0
            } else if matches!(cell.semitone_from_root, 3 | 4 | 7) {
                0.75
            } else {
                0.5
            };
            weights.insert(pos, weight);
        }
        weights
    }

    pub fn playable_cell_count(&self) -> usize {
        self.cells.len()
    }
}
