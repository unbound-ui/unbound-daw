use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

pub const GUITAR_STRING_COUNT: usize = 6;
pub const GUITAR_FRET_WINDOW: u8 = 5;
pub const MAX_CAPO_FRET: u8 = 9;
pub const PIANO_KEY_COUNT: usize = 24;
pub const PIANO_BASE_MIDI: u8 = 60;
pub const STANDARD_TUNING_MIDI: [u8; GUITAR_STRING_COUNT] = [40, 45, 50, 55, 59, 64];

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum PitchClass {
    #[default]
    C = 0,
    Cs = 1,
    D = 2,
    Ds = 3,
    E = 4,
    F = 5,
    Fs = 6,
    G = 7,
    Gs = 8,
    A = 9,
    As = 10,
    B = 11,
}

impl PitchClass {
    pub const ALL: [Self; 12] = [
        Self::C,
        Self::Cs,
        Self::D,
        Self::Ds,
        Self::E,
        Self::F,
        Self::Fs,
        Self::G,
        Self::Gs,
        Self::A,
        Self::As,
        Self::B,
    ];

    #[must_use]
    pub const fn semitone(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub const fn from_semitone(value: u8) -> Self {
        match value % 12 {
            0 => Self::C,
            1 => Self::Cs,
            2 => Self::D,
            3 => Self::Ds,
            4 => Self::E,
            5 => Self::F,
            6 => Self::Fs,
            7 => Self::G,
            8 => Self::Gs,
            9 => Self::A,
            10 => Self::As,
            _ => Self::B,
        }
    }

    #[must_use]
    pub const fn transpose(self, semitones: i8) -> Self {
        let shifted = (self as i16 + semitones as i16).rem_euclid(12) as u8;
        Self::from_semitone(shifted)
    }

    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::Cs => "C#",
            Self::D => "D",
            Self::Ds => "Eb",
            Self::E => "E",
            Self::F => "F",
            Self::Fs => "F#",
            Self::G => "G",
            Self::Gs => "Ab",
            Self::A => "A",
            Self::As => "Bb",
            Self::B => "B",
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ChordQuality {
    #[default]
    Maj,
    Min,
    Dom7,
    Maj7,
    Min7,
    Sus2,
    Sus4,
    Add9,
    Dim,
    Aug,
    SlashThird,
    SlashFifth,
}

impl ChordQuality {
    pub const ALL: [Self; 12] = [
        Self::Maj,
        Self::Min,
        Self::Dom7,
        Self::Maj7,
        Self::Min7,
        Self::Sus2,
        Self::Sus4,
        Self::Add9,
        Self::Dim,
        Self::Aug,
        Self::SlashThird,
        Self::SlashFifth,
    ];

    #[must_use]
    pub const fn intervals(self) -> &'static [u8] {
        match self {
            Self::Maj | Self::SlashThird | Self::SlashFifth => &[0, 4, 7],
            Self::Min => &[0, 3, 7],
            Self::Dom7 => &[0, 4, 7, 10],
            Self::Maj7 => &[0, 4, 7, 11],
            Self::Min7 => &[0, 3, 7, 10],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Add9 => &[0, 2, 4, 7],
            Self::Dim => &[0, 3, 6],
            Self::Aug => &[0, 4, 8],
        }
    }

    #[must_use]
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Maj => "",
            Self::Min => "m",
            Self::Dom7 => "7",
            Self::Maj7 => "maj7",
            Self::Min7 => "m7",
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
            Self::Add9 => "add9",
            Self::Dim => "dim",
            Self::Aug => "aug",
            Self::SlashThird => "/3",
            Self::SlashFifth => "/5",
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Maj => "大三和弦",
            Self::Min => "小三和弦",
            Self::Dom7 => "属七和弦",
            Self::Maj7 => "大七和弦",
            Self::Min7 => "小七和弦",
            Self::Sus2 => "挂二和弦",
            Self::Sus4 => "挂四和弦",
            Self::Add9 => "加九和弦",
            Self::Dim => "减三和弦",
            Self::Aug => "增三和弦",
            Self::SlashThird => "第一转位斜杠",
            Self::SlashFifth => "第二转位斜杠",
        }
    }

    #[must_use]
    pub fn format_chord_name(self, root: PitchClass) -> String {
        match self {
            Self::SlashThird => {
                let bass = root.transpose(4);
                format!("{}/{}", root.display_name(), bass.display_name())
            }
            Self::SlashFifth => {
                let bass = root.transpose(7);
                format!("{}/{}", root.display_name(), bass.display_name())
            }
            _ => format!("{}{}", root.display_name(), self.suffix()),
        }
    }

    #[must_use]
    pub fn pitch_classes(self, root: PitchClass) -> BTreeSet<PitchClass> {
        let mut set = BTreeSet::new();
        for &interval in self.intervals() {
            set.insert(root.transpose(interval as i8));
        }
        set
    }

    #[must_use]
    pub const fn slash_bass(self, root: PitchClass) -> Option<PitchClass> {
        match self {
            Self::SlashThird => Some(root.transpose(4)),
            Self::SlashFifth => Some(root.transpose(7)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BarreSpan {
    pub fret: u8,
    pub start_string: u8,
    pub end_string: u8,
    pub finger: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuitarVoicing {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub base_fret: u8,
    pub frets: [Option<u8>; GUITAR_STRING_COUNT],
    pub fingers: [u8; GUITAR_STRING_COUNT],
    pub barre: Option<BarreSpan>,
}

impl GuitarVoicing {
    #[must_use]
    pub fn chord_name(&self) -> String {
        self.quality.format_chord_name(self.root)
    }

    #[must_use]
    pub fn sounding_midi_notes(&self, capo_fret: u8) -> Vec<u8> {
        let capo = capo_fret.min(MAX_CAPO_FRET);
        let mut notes = Vec::with_capacity(GUITAR_STRING_COUNT);
        for (idx, fret_opt) in self.frets.iter().enumerate() {
            if let Some(fret) = fret_opt {
                notes.push(
                    STANDARD_TUNING_MIDI[idx]
                        .saturating_add(*fret)
                        .saturating_add(capo),
                );
            }
        }
        notes
    }

    #[must_use]
    pub fn sounding_pitch_classes(&self, capo_fret: u8) -> BTreeSet<PitchClass> {
        let mut pcs = BTreeSet::new();
        for midi in self.sounding_midi_notes(capo_fret) {
            pcs.insert(PitchClass::from_semitone(midi));
        }
        pcs
    }

    #[must_use]
    pub fn apply_capo(&self, capo_fret: u8) -> CapoTransposedVoicing {
        let capo = capo_fret.min(MAX_CAPO_FRET);
        let sounding_root = self.root.transpose(capo as i8);
        let mut absolute_frets = [None; GUITAR_STRING_COUNT];
        for (idx, fret_opt) in self.frets.iter().enumerate() {
            absolute_frets[idx] = fret_opt.map(|f| f.saturating_add(capo));
        }
        CapoTransposedVoicing {
            capo_fret: capo,
            shape_voicing: *self,
            shape_chord_name: self.chord_name(),
            sounding_root,
            sounding_chord_name: self.quality.format_chord_name(sounding_root),
            absolute_frets,
            sounding_midi_notes: self.sounding_midi_notes(capo),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapoTransposedVoicing {
    pub capo_fret: u8,
    pub shape_voicing: GuitarVoicing,
    pub shape_chord_name: String,
    pub sounding_root: PitchClass,
    pub sounding_chord_name: String,
    pub absolute_frets: [Option<u8>; GUITAR_STRING_COUNT],
    pub sounding_midi_notes: Vec<u8>,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum PianoInversion {
    #[default]
    RootPosition,
    FirstInversion,
    SecondInversion,
}

impl PianoInversion {
    pub const ALL: [Self; 3] = [
        Self::RootPosition,
        Self::FirstInversion,
        Self::SecondInversion,
    ];

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::RootPosition => Self::FirstInversion,
            Self::FirstInversion => Self::SecondInversion,
            Self::SecondInversion => Self::RootPosition,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PianoChordVoicing {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub inversion: PianoInversion,
    pub root_key_index: u8,
    pub active_keys: BTreeSet<u8>,
}

#[must_use]
pub fn compute_piano_chord_voicing(
    root: PitchClass,
    quality: ChordQuality,
    inversion: PianoInversion,
) -> PianoChordVoicing {
    let base_root = root.semitone();
    let intervals = quality.intervals();
    let mut keys: Vec<u8> = intervals
        .iter()
        .map(|&interval| base_root.saturating_add(interval))
        .collect();

    let rotate_count = match inversion {
        PianoInversion::RootPosition => 0,
        PianoInversion::FirstInversion => 1.min(keys.len().saturating_sub(1)),
        PianoInversion::SecondInversion => 2.min(keys.len().saturating_sub(1)),
    };

    for idx in 0..rotate_count {
        if let Some(note) = keys.get_mut(idx) {
            *note = note.saturating_add(12);
        }
    }

    if let Some(max_key) = keys.iter().copied().max()
        && max_key >= PIANO_KEY_COUNT as u8
    {
        let octaves_down = (max_key - (PIANO_KEY_COUNT as u8 - 1)).div_ceil(12);
        let shift = octaves_down.saturating_mul(12);
        let can_shift = keys.iter().all(|&k| k >= shift);
        if can_shift {
            for note in &mut keys {
                *note = note.saturating_sub(shift);
            }
        } else {
            for note in &mut keys {
                while *note >= PIANO_KEY_COUNT as u8 {
                    *note = note.saturating_sub(12);
                }
            }
        }
    }

    let mut active_keys = BTreeSet::new();
    let mut root_key_index = base_root % 12;
    for key in keys {
        let clamped = key % PIANO_KEY_COUNT as u8;
        if clamped % 12 == base_root {
            root_key_index = clamped;
        }
        active_keys.insert(clamped);
    }

    PianoChordVoicing {
        root,
        quality,
        inversion,
        root_key_index,
        active_keys,
    }
}

#[derive(Debug, Clone, Copy)]
struct MovableTemplate {
    anchor_root: PitchClass,
    offsets: [Option<u8>; GUITAR_STRING_COUNT],
    fingers: [u8; GUITAR_STRING_COUNT],
    barre: Option<(u8, u8, u8, u8)>,
}

const E_MAJ_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::E,
    offsets: [Some(0), Some(2), Some(2), Some(1), Some(0), Some(0)],
    fingers: [1, 3, 4, 2, 1, 1],
    barre: Some((0, 0, 5, 1)),
};

const A_MAJ_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::A,
    offsets: [None, Some(0), Some(2), Some(2), Some(2), Some(0)],
    fingers: [0, 1, 2, 3, 4, 1],
    barre: Some((0, 1, 5, 1)),
};

const E_MIN_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::E,
    offsets: [Some(0), Some(2), Some(2), Some(0), Some(0), Some(0)],
    fingers: [1, 3, 4, 1, 1, 1],
    barre: Some((0, 0, 5, 1)),
};

const A_MIN_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::A,
    offsets: [None, Some(0), Some(2), Some(2), Some(1), Some(0)],
    fingers: [0, 1, 3, 4, 2, 1],
    barre: Some((0, 1, 5, 1)),
};

const E_DOM7_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::E,
    offsets: [Some(0), Some(2), Some(0), Some(1), Some(0), Some(0)],
    fingers: [1, 3, 1, 2, 1, 1],
    barre: Some((0, 0, 5, 1)),
};

const A_DOM7_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::A,
    offsets: [None, Some(0), Some(2), Some(0), Some(2), Some(0)],
    fingers: [0, 1, 3, 1, 4, 1],
    barre: Some((0, 1, 5, 1)),
};

const E_MAJ7_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::E,
    offsets: [Some(0), None, Some(1), Some(1), Some(0), None],
    fingers: [1, 0, 3, 4, 2, 0],
    barre: None,
};

const A_MAJ7_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::A,
    offsets: [None, Some(0), Some(2), Some(1), Some(2), Some(0)],
    fingers: [0, 1, 3, 2, 4, 1],
    barre: Some((0, 1, 5, 1)),
};

const E_MIN7_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::E,
    offsets: [Some(0), Some(2), Some(0), Some(0), Some(0), Some(0)],
    fingers: [1, 3, 1, 1, 1, 1],
    barre: Some((0, 0, 5, 1)),
};

const A_MIN7_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::A,
    offsets: [None, Some(0), Some(2), Some(0), Some(1), Some(0)],
    fingers: [0, 1, 3, 1, 2, 1],
    barre: Some((0, 1, 5, 1)),
};

const A_SUS2_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::A,
    offsets: [None, Some(0), Some(2), Some(2), Some(0), Some(0)],
    fingers: [0, 1, 3, 4, 1, 1],
    barre: Some((0, 1, 5, 1)),
};

const E_SUS4_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::E,
    offsets: [Some(0), Some(2), Some(2), Some(2), Some(0), Some(0)],
    fingers: [1, 2, 3, 4, 1, 1],
    barre: Some((0, 0, 5, 1)),
};

const A_SUS4_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::A,
    offsets: [None, Some(0), Some(2), Some(2), Some(3), Some(0)],
    fingers: [0, 1, 2, 3, 4, 1],
    barre: Some((0, 1, 5, 1)),
};

const E_ADD9_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::E,
    offsets: [Some(0), Some(2), Some(4), Some(1), Some(0), Some(0)],
    fingers: [1, 3, 4, 2, 1, 1],
    barre: Some((0, 0, 5, 1)),
};

const A_ADD9_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::A,
    offsets: [None, Some(0), Some(2), Some(4), Some(2), Some(0)],
    fingers: [0, 1, 2, 4, 3, 1],
    barre: Some((0, 1, 5, 1)),
};

const D_DIM_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::D,
    offsets: [None, None, Some(0), Some(1), Some(3), Some(1)],
    fingers: [0, 0, 1, 2, 4, 3],
    barre: None,
};

const A_DIM_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::A,
    offsets: [None, Some(0), Some(1), Some(2), Some(1), None],
    fingers: [0, 1, 2, 4, 3, 0],
    barre: None,
};

const D_AUG_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::D,
    offsets: [None, None, Some(0), Some(3), Some(3), Some(2)],
    fingers: [0, 0, 1, 3, 4, 2],
    barre: None,
};

const A_AUG_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::A,
    offsets: [None, Some(0), Some(3), Some(2), Some(2), None],
    fingers: [0, 1, 4, 2, 3, 0],
    barre: None,
};

const C_SLASH_THIRD_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::C,
    offsets: [None, None, Some(2), Some(0), Some(1), Some(0)],
    fingers: [0, 0, 3, 1, 2, 1],
    barre: Some((0, 3, 5, 1)),
};

const A_SLASH_THIRD_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::A,
    offsets: [None, Some(4), Some(2), Some(2), Some(2), None],
    fingers: [0, 4, 1, 1, 1, 0],
    barre: Some((2, 2, 4, 1)),
};

const E_SLASH_FIFTH_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::E,
    offsets: [None, Some(2), Some(2), Some(1), Some(0), Some(0)],
    fingers: [0, 3, 4, 2, 1, 1],
    barre: Some((0, 4, 5, 1)),
};

const A_SLASH_FIFTH_TEMPLATE: MovableTemplate = MovableTemplate {
    anchor_root: PitchClass::A,
    offsets: [Some(0), Some(0), Some(2), Some(2), Some(2), Some(0)],
    fingers: [1, 1, 2, 3, 4, 1],
    barre: Some((0, 0, 5, 1)),
};

#[must_use]
const fn instantiate_movable(
    root: PitchClass,
    quality: ChordQuality,
    template: MovableTemplate,
) -> GuitarVoicing {
    let shift = ((root.semitone() + 12) - template.anchor_root.semitone()) % 12;
    let mut frets = [None; GUITAR_STRING_COUNT];
    let mut min_nonzero: u8 = 255;
    let mut idx = 0;
    while idx < GUITAR_STRING_COUNT {
        if let Some(off) = template.offsets[idx] {
            let f = off + shift;
            frets[idx] = Some(f);
            if f > 0 && f < min_nonzero {
                min_nonzero = f;
            }
        }
        idx += 1;
    }
    let base_fret = if shift == 0 || min_nonzero == 255 {
        1
    } else {
        min_nonzero
    };
    let barre = if shift == 0 {
        None
    } else if let Some((b_off, s_start, s_end, finger)) = template.barre {
        Some(BarreSpan {
            fret: b_off + shift,
            start_string: s_start,
            end_string: s_end,
            finger,
        })
    } else {
        None
    };

    GuitarVoicing {
        root,
        quality,
        base_fret,
        frets,
        fingers: template.fingers,
        barre,
    }
}

#[must_use]
const fn open_voicing_override(root: PitchClass, quality: ChordQuality) -> Option<GuitarVoicing> {
    match (root, quality) {
        (PitchClass::C, ChordQuality::Maj) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, Some(3), Some(2), Some(0), Some(1), Some(0)],
            fingers: [0, 3, 2, 0, 1, 0],
            barre: None,
        }),
        (PitchClass::D, ChordQuality::Maj) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, None, Some(0), Some(2), Some(3), Some(2)],
            fingers: [0, 0, 0, 1, 3, 2],
            barre: None,
        }),
        (PitchClass::E, ChordQuality::Maj) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [Some(0), Some(2), Some(2), Some(1), Some(0), Some(0)],
            fingers: [0, 2, 3, 1, 0, 0],
            barre: None,
        }),
        (PitchClass::G, ChordQuality::Maj) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [Some(3), Some(2), Some(0), Some(0), Some(0), Some(3)],
            fingers: [2, 1, 0, 0, 0, 3],
            barre: None,
        }),
        (PitchClass::A, ChordQuality::Maj) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, Some(0), Some(2), Some(2), Some(2), Some(0)],
            fingers: [0, 0, 1, 2, 3, 0],
            barre: None,
        }),
        (PitchClass::D, ChordQuality::Min) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, None, Some(0), Some(2), Some(3), Some(1)],
            fingers: [0, 0, 0, 2, 3, 1],
            barre: None,
        }),
        (PitchClass::E, ChordQuality::Min) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [Some(0), Some(2), Some(2), Some(0), Some(0), Some(0)],
            fingers: [0, 2, 3, 0, 0, 0],
            barre: None,
        }),
        (PitchClass::A, ChordQuality::Min) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, Some(0), Some(2), Some(2), Some(1), Some(0)],
            fingers: [0, 0, 2, 3, 1, 0],
            barre: None,
        }),
        (PitchClass::D, ChordQuality::Dom7) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, None, Some(0), Some(2), Some(1), Some(2)],
            fingers: [0, 0, 0, 2, 1, 3],
            barre: None,
        }),
        (PitchClass::E, ChordQuality::Dom7) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [Some(0), Some(2), Some(0), Some(1), Some(0), Some(0)],
            fingers: [0, 2, 0, 1, 0, 0],
            barre: None,
        }),
        (PitchClass::G, ChordQuality::Dom7) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [Some(3), Some(2), Some(0), Some(0), Some(0), Some(1)],
            fingers: [3, 2, 0, 0, 0, 1],
            barre: None,
        }),
        (PitchClass::A, ChordQuality::Dom7) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, Some(0), Some(2), Some(0), Some(2), Some(0)],
            fingers: [0, 0, 2, 0, 3, 0],
            barre: None,
        }),
        (PitchClass::C, ChordQuality::Maj7) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, Some(3), Some(2), Some(0), Some(0), Some(0)],
            fingers: [0, 3, 2, 0, 0, 0],
            barre: None,
        }),
        (PitchClass::D, ChordQuality::Maj7) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, None, Some(0), Some(2), Some(2), Some(2)],
            fingers: [0, 0, 0, 1, 2, 3],
            barre: None,
        }),
        (PitchClass::F, ChordQuality::Maj7) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, None, Some(3), Some(2), Some(1), Some(0)],
            fingers: [0, 0, 3, 2, 1, 0],
            barre: None,
        }),
        (PitchClass::G, ChordQuality::Maj7) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [Some(3), Some(2), Some(0), Some(0), Some(0), Some(2)],
            fingers: [3, 2, 0, 0, 0, 1],
            barre: None,
        }),
        (PitchClass::A, ChordQuality::Maj7) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, Some(0), Some(2), Some(1), Some(2), Some(0)],
            fingers: [0, 0, 2, 1, 3, 0],
            barre: None,
        }),
        (PitchClass::D, ChordQuality::Min7) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, None, Some(0), Some(2), Some(1), Some(1)],
            fingers: [0, 0, 0, 2, 1, 1],
            barre: Some(BarreSpan {
                fret: 1,
                start_string: 4,
                end_string: 5,
                finger: 1,
            }),
        }),
        (PitchClass::E, ChordQuality::Min7) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [Some(0), Some(2), Some(0), Some(0), Some(0), Some(0)],
            fingers: [0, 2, 0, 0, 0, 0],
            barre: None,
        }),
        (PitchClass::A, ChordQuality::Min7) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, Some(0), Some(2), Some(0), Some(1), Some(0)],
            fingers: [0, 0, 2, 0, 1, 0],
            barre: None,
        }),
        (PitchClass::C, ChordQuality::Sus2) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, Some(3), Some(0), Some(0), Some(1), Some(3)],
            fingers: [0, 2, 0, 0, 1, 3],
            barre: None,
        }),
        (PitchClass::D, ChordQuality::Sus2) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, None, Some(0), Some(2), Some(3), Some(0)],
            fingers: [0, 0, 0, 1, 3, 0],
            barre: None,
        }),
        (PitchClass::A, ChordQuality::Sus2) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, Some(0), Some(2), Some(2), Some(0), Some(0)],
            fingers: [0, 0, 1, 2, 0, 0],
            barre: None,
        }),
        (PitchClass::D, ChordQuality::Sus4) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, None, Some(0), Some(2), Some(3), Some(3)],
            fingers: [0, 0, 0, 1, 3, 4],
            barre: None,
        }),
        (PitchClass::E, ChordQuality::Sus4) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [Some(0), Some(2), Some(2), Some(2), Some(0), Some(0)],
            fingers: [0, 1, 2, 3, 0, 0],
            barre: None,
        }),
        (PitchClass::A, ChordQuality::Sus4) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, Some(0), Some(2), Some(2), Some(3), Some(0)],
            fingers: [0, 0, 1, 2, 3, 0],
            barre: None,
        }),
        (PitchClass::C, ChordQuality::Add9) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, Some(3), Some(2), Some(0), Some(3), Some(0)],
            fingers: [0, 2, 1, 0, 3, 0],
            barre: None,
        }),
        (PitchClass::G, ChordQuality::Add9) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [Some(3), Some(0), Some(0), Some(2), Some(0), Some(3)],
            fingers: [2, 0, 0, 1, 0, 3],
            barre: None,
        }),
        (PitchClass::C, ChordQuality::SlashThird) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [Some(0), Some(3), Some(2), Some(0), Some(1), Some(0)],
            fingers: [0, 3, 2, 0, 1, 0],
            barre: None,
        }),
        (PitchClass::C, ChordQuality::SlashFifth) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [Some(3), Some(3), Some(2), Some(0), Some(1), Some(0)],
            fingers: [3, 4, 2, 0, 1, 0],
            barre: None,
        }),
        (PitchClass::D, ChordQuality::SlashThird) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [Some(2), Some(0), Some(0), Some(2), Some(3), Some(2)],
            fingers: [1, 0, 0, 2, 4, 3],
            barre: None,
        }),
        (PitchClass::G, ChordQuality::SlashThird) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [None, Some(2), Some(0), Some(0), Some(3), Some(3)],
            fingers: [0, 1, 0, 0, 3, 4],
            barre: None,
        }),
        (PitchClass::A, ChordQuality::SlashFifth) => Some(GuitarVoicing {
            root,
            quality,
            base_fret: 1,
            frets: [Some(0), Some(0), Some(2), Some(2), Some(2), Some(0)],
            fingers: [0, 0, 1, 2, 3, 0],
            barre: None,
        }),
        _ => None,
    }
}

#[must_use]
const fn prefer_a_shape(root: PitchClass) -> bool {
    matches!(
        root,
        PitchClass::A
            | PitchClass::As
            | PitchClass::B
            | PitchClass::C
            | PitchClass::Cs
            | PitchClass::D
            | PitchClass::Ds
    )
}

#[must_use]
pub const fn primary_guitar_voicing(root: PitchClass, quality: ChordQuality) -> GuitarVoicing {
    if let Some(open) = open_voicing_override(root, quality) {
        return open;
    }
    let use_a = prefer_a_shape(root);
    let template = match quality {
        ChordQuality::Maj => {
            if use_a {
                A_MAJ_TEMPLATE
            } else {
                E_MAJ_TEMPLATE
            }
        }
        ChordQuality::Min => {
            if use_a {
                A_MIN_TEMPLATE
            } else {
                E_MIN_TEMPLATE
            }
        }
        ChordQuality::Dom7 => {
            if use_a {
                A_DOM7_TEMPLATE
            } else {
                E_DOM7_TEMPLATE
            }
        }
        ChordQuality::Maj7 => {
            if use_a {
                A_MAJ7_TEMPLATE
            } else {
                E_MAJ7_TEMPLATE
            }
        }
        ChordQuality::Min7 => {
            if use_a {
                A_MIN7_TEMPLATE
            } else {
                E_MIN7_TEMPLATE
            }
        }
        ChordQuality::Sus2 => A_SUS2_TEMPLATE,
        ChordQuality::Sus4 => {
            if use_a {
                A_SUS4_TEMPLATE
            } else {
                E_SUS4_TEMPLATE
            }
        }
        ChordQuality::Add9 => {
            if use_a {
                A_ADD9_TEMPLATE
            } else {
                E_ADD9_TEMPLATE
            }
        }
        ChordQuality::Dim => {
            if use_a {
                A_DIM_TEMPLATE
            } else {
                D_DIM_TEMPLATE
            }
        }
        ChordQuality::Aug => {
            if use_a {
                A_AUG_TEMPLATE
            } else {
                D_AUG_TEMPLATE
            }
        }
        ChordQuality::SlashThird => {
            if matches!(
                root,
                PitchClass::C
                    | PitchClass::Cs
                    | PitchClass::D
                    | PitchClass::Ds
                    | PitchClass::E
                    | PitchClass::F
            ) {
                C_SLASH_THIRD_TEMPLATE
            } else {
                A_SLASH_THIRD_TEMPLATE
            }
        }
        ChordQuality::SlashFifth => {
            if use_a {
                A_SLASH_FIFTH_TEMPLATE
            } else {
                E_SLASH_FIFTH_TEMPLATE
            }
        }
    };
    instantiate_movable(root, quality, template)
}

#[must_use]
pub const fn alternate_guitar_voicing(root: PitchClass, quality: ChordQuality) -> GuitarVoicing {
    let use_a = !prefer_a_shape(root);
    let template = match quality {
        ChordQuality::Maj => {
            if use_a {
                A_MAJ_TEMPLATE
            } else {
                E_MAJ_TEMPLATE
            }
        }
        ChordQuality::Min => {
            if use_a {
                A_MIN_TEMPLATE
            } else {
                E_MIN_TEMPLATE
            }
        }
        ChordQuality::Dom7 => {
            if use_a {
                A_DOM7_TEMPLATE
            } else {
                E_DOM7_TEMPLATE
            }
        }
        ChordQuality::Maj7 => {
            if use_a {
                A_MAJ7_TEMPLATE
            } else {
                E_MAJ7_TEMPLATE
            }
        }
        ChordQuality::Min7 => {
            if use_a {
                A_MIN7_TEMPLATE
            } else {
                E_MIN7_TEMPLATE
            }
        }
        ChordQuality::Sus2 => A_SUS2_TEMPLATE,
        ChordQuality::Sus4 => {
            if use_a {
                A_SUS4_TEMPLATE
            } else {
                E_SUS4_TEMPLATE
            }
        }
        ChordQuality::Add9 => {
            if use_a {
                A_ADD9_TEMPLATE
            } else {
                E_ADD9_TEMPLATE
            }
        }
        ChordQuality::Dim => {
            if use_a {
                A_DIM_TEMPLATE
            } else {
                D_DIM_TEMPLATE
            }
        }
        ChordQuality::Aug => {
            if use_a {
                A_AUG_TEMPLATE
            } else {
                D_AUG_TEMPLATE
            }
        }
        ChordQuality::SlashThird => A_SLASH_THIRD_TEMPLATE,
        ChordQuality::SlashFifth => {
            if use_a {
                A_SLASH_FIFTH_TEMPLATE
            } else {
                E_SLASH_FIFTH_TEMPLATE
            }
        }
    };
    instantiate_movable(root, quality, template)
}

#[must_use]
pub fn all_curated_guitar_voicings() -> Vec<GuitarVoicing> {
    let mut voicings = Vec::with_capacity(PitchClass::ALL.len() * ChordQuality::ALL.len());
    for root in PitchClass::ALL {
        for quality in ChordQuality::ALL {
            voicings.push(primary_guitar_voicing(root, quality));
        }
    }
    voicings
}

#[must_use]
pub fn lookup_guitar_voicings(root: PitchClass, quality: ChordQuality) -> Vec<GuitarVoicing> {
    let primary = primary_guitar_voicing(root, quality);
    let alternate = alternate_guitar_voicing(root, quality);
    if primary == alternate {
        vec![primary]
    } else {
        vec![primary, alternate]
    }
}

#[must_use]
pub fn lookup_guitar_voicing_for_sounding_with_capo(
    sounding_root: PitchClass,
    quality: ChordQuality,
    capo_fret: u8,
    voicing_index: usize,
) -> CapoTransposedVoicing {
    let capo = capo_fret.min(MAX_CAPO_FRET);
    let shape_root = sounding_root.transpose(-(capo as i8));
    let list = lookup_guitar_voicings(shape_root, quality);
    let selected = list
        .get(voicing_index % list.len().max(1))
        .copied()
        .unwrap_or_else(|| primary_guitar_voicing(shape_root, quality));
    selected.apply_capo(capo)
}
