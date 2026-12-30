use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::fretboard::{EnharmonicSpelling, pitch_class_name};
use super::tuning::StringTuningProfile;
use super::{
    GuitarModelError, MAX_CAPO_FRET, MAX_GUITAR_FRETS, MAX_GUITAR_STRINGS, MIN_GUITAR_STRINGS,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BarreSpan {
    pub fret: u8,
    pub from_string: u8,
    pub to_string: u8,
    pub finger: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CagedShape {
    C,
    A,
    G,
    E,
    D,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ChordQuality {
    Major,
    Minor,
    Dominant7,
    Major7,
    Minor7,
    Power5,
    Sus2,
    Sus4,
    Dim,
    Aug,
    Add9,
    Minor7Flat5,
}

impl ChordQuality {
    pub const fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::Power5 => &[0, 7],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Dim => &[0, 3, 6],
            Self::Aug => &[0, 4, 8],
            Self::Add9 => &[0, 2, 4, 7],
            Self::Minor7Flat5 => &[0, 3, 6, 10],
        }
    }

    pub const fn essential_intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Dominant7 => &[0, 4, 10],
            Self::Major7 => &[0, 4, 11],
            Self::Minor7 => &[0, 3, 10],
            Self::Power5 => &[0, 7],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Dim => &[0, 3, 6],
            Self::Aug => &[0, 4, 8],
            Self::Add9 => &[0, 2, 4],
            Self::Minor7Flat5 => &[0, 3, 6, 10],
        }
    }

    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Dominant7 => "7",
            Self::Major7 => "maj7",
            Self::Minor7 => "m7",
            Self::Power5 => "5",
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
            Self::Dim => "dim",
            Self::Aug => "aug",
            Self::Add9 => "add9",
            Self::Minor7Flat5 => "m7b5",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuitarChordVoicing {
    pub id: String,
    pub symbol: String,
    pub root_pitch_class: u8,
    pub base_fret: u8,
    pub frets: Vec<Option<u8>>,
    pub fingers: Vec<u8>,
    pub barre_fret: Option<u8>,
}

impl GuitarChordVoicing {
    pub fn validate(&self) -> Result<(), GuitarModelError> {
        if self.id.trim().is_empty() {
            return Err(GuitarModelError::EmptyVoicingId);
        }
        if self.symbol.trim().is_empty() {
            return Err(GuitarModelError::EmptyVoicingSymbol);
        }
        if self.root_pitch_class >= 12 {
            return Err(GuitarModelError::InvalidRootPitchClass {
                root_pitch_class: self.root_pitch_class,
            });
        }
        let count = self.frets.len();
        if !(MIN_GUITAR_STRINGS..=MAX_GUITAR_STRINGS).contains(&count) {
            return Err(GuitarModelError::InvalidVoicingStringCount {
                count,
                min: MIN_GUITAR_STRINGS,
                max: MAX_GUITAR_STRINGS,
            });
        }
        if self.fingers.len() != count {
            return Err(GuitarModelError::VoicingFingerLengthMismatch {
                frets: count,
                fingers: self.fingers.len(),
            });
        }
        if self.base_fret > MAX_GUITAR_FRETS {
            return Err(GuitarModelError::InvalidVoicingBaseFret {
                base_fret: self.base_fret,
                max: MAX_GUITAR_FRETS,
            });
        }
        if let Some(barre) = self.barre_fret
            && (barre == 0 || barre > MAX_GUITAR_FRETS)
        {
            return Err(GuitarModelError::InvalidBarreFret {
                barre_fret: barre,
                max: MAX_GUITAR_FRETS,
            });
        }

        let mut sounding = 0usize;
        for (string_index, (&fret_opt, &finger)) in
            self.frets.iter().zip(self.fingers.iter()).enumerate()
        {
            if finger > 4 {
                return Err(GuitarModelError::InvalidFingerNumber {
                    string_index,
                    finger,
                });
            }
            match fret_opt {
                None => {
                    if finger != 0 {
                        return Err(GuitarModelError::InvalidFingerNumber {
                            string_index,
                            finger,
                        });
                    }
                }
                Some(0) => {
                    sounding += 1;
                    if finger != 0 {
                        return Err(GuitarModelError::InvalidFingerNumber {
                            string_index,
                            finger,
                        });
                    }
                }
                Some(fret) => {
                    if fret > MAX_GUITAR_FRETS {
                        return Err(GuitarModelError::InvalidVoicingFret {
                            string_index,
                            fret,
                            max: MAX_GUITAR_FRETS,
                        });
                    }
                    if finger == 0 {
                        return Err(GuitarModelError::InvalidFingerNumber {
                            string_index,
                            finger,
                        });
                    }
                    sounding += 1;
                }
            }
        }
        if sounding < 2 {
            return Err(GuitarModelError::EmptyVoicingSoundingStrings);
        }
        Ok(())
    }

    pub fn barre_span(&self) -> Option<BarreSpan> {
        let barre_fret = self.barre_fret?;
        let mut from_string: Option<u8> = None;
        let mut to_string: Option<u8> = None;
        let mut finger: u8 = 0;
        for (idx, (&fret_opt, &fng)) in self.frets.iter().zip(self.fingers.iter()).enumerate() {
            if fret_opt == Some(barre_fret)
                && fng > 0
                && let Ok(s_idx) = u8::try_from(idx)
            {
                if from_string.is_none() {
                    from_string = Some(s_idx);
                    finger = fng;
                }
                to_string = Some(s_idx);
            }
        }
        let from = from_string?;
        let to = to_string?;
        if to > from && finger > 0 {
            Some(BarreSpan {
                fret: barre_fret,
                from_string: from,
                to_string: to,
                finger,
            })
        } else {
            None
        }
    }

    pub fn sounding_pitches(
        &self,
        tuning: &StringTuningProfile,
    ) -> Result<Vec<u8>, GuitarModelError> {
        self.validate()?;
        tuning.validate()?;
        if self.frets.len() != tuning.string_count() {
            return Err(GuitarModelError::InvalidVoicingStringCount {
                count: self.frets.len(),
                min: tuning.string_count(),
                max: tuning.string_count(),
            });
        }
        let mut pitches = Vec::new();
        for (idx, &fret_opt) in self.frets.iter().enumerate() {
            let Some(rel_fret) = fret_opt else {
                continue;
            };
            let Ok(string_index) = u8::try_from(idx) else {
                continue;
            };
            let Some(pitch) = tuning.pitch_at_capo_relative(string_index, rel_fret) else {
                return Err(GuitarModelError::FretPositionOutOfBounds {
                    string_index,
                    string_count: tuning.string_count(),
                    fret: rel_fret.saturating_add(tuning.capo_fret),
                    fret_count: tuning.fret_count,
                });
            };
            pitches.push(pitch);
        }
        Ok(pitches)
    }

    pub fn sounding_pitch_classes(
        &self,
        tuning: &StringTuningProfile,
    ) -> Result<BTreeSet<u8>, GuitarModelError> {
        let pitches = self.sounding_pitches(tuning)?;
        Ok(pitches.into_iter().map(|p| p % 12).collect())
    }

    pub fn verify_against_quality(
        &self,
        tuning: &StringTuningProfile,
        quality: ChordQuality,
    ) -> Result<(), GuitarModelError> {
        let pcs = self.sounding_pitch_classes(tuning)?;
        let allowed: BTreeSet<u8> = quality
            .intervals()
            .iter()
            .map(|&iv| (self.root_pitch_class + iv) % 12)
            .collect();
        for &pc in &pcs {
            if !allowed.contains(&pc) {
                return Err(GuitarModelError::VoicingPitchMismatch {
                    voicing_id: self.id.clone(),
                    pitch_class: pc,
                });
            }
        }
        for &iv in quality.essential_intervals() {
            let required = (self.root_pitch_class + iv) % 12;
            if !pcs.contains(&required) {
                return Err(GuitarModelError::VoicingPitchMismatch {
                    voicing_id: self.id.clone(),
                    pitch_class: required,
                });
            }
        }
        Ok(())
    }

    pub fn transpose_for_capo(&self, capo_fret: u8) -> Result<Self, GuitarModelError> {
        self.validate()?;
        if capo_fret > MAX_CAPO_FRET {
            return Err(GuitarModelError::InvalidCapoFret {
                capo_fret,
                max_capo: MAX_CAPO_FRET,
                fret_count: MAX_GUITAR_FRETS,
            });
        }
        let new_root = (self.root_pitch_class + capo_fret) % 12;
        let quality = chord_quality_from_symbol(&self.symbol).unwrap_or(ChordQuality::Major);
        let new_symbol = format!(
            "{}{}",
            pitch_class_name(new_root, EnharmonicSpelling::Sharp),
            quality.suffix()
        );
        Ok(Self {
            id: format!("{}_capo{}", self.id, capo_fret),
            symbol: new_symbol,
            root_pitch_class: new_root,
            base_fret: self.base_fret,
            frets: self.frets.clone(),
            fingers: self.fingers.clone(),
            barre_fret: self.barre_fret,
        })
    }
}

pub fn chord_quality_from_symbol(symbol: &str) -> Option<ChordQuality> {
    let trimmed = symbol.trim();
    if trimmed.is_empty() {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let root_len = if bytes.len() >= 2 && matches!(bytes[1], b'#' | b'b') {
        2
    } else {
        1
    };
    let suffix = &trimmed[root_len..];
    match suffix {
        "" => Some(ChordQuality::Major),
        "m" => Some(ChordQuality::Minor),
        "7" => Some(ChordQuality::Dominant7),
        "maj7" => Some(ChordQuality::Major7),
        "m7" => Some(ChordQuality::Minor7),
        "5" => Some(ChordQuality::Power5),
        "sus2" => Some(ChordQuality::Sus2),
        "sus4" => Some(ChordQuality::Sus4),
        "dim" => Some(ChordQuality::Dim),
        "aug" => Some(ChordQuality::Aug),
        "add9" => Some(ChordQuality::Add9),
        "m7b5" => Some(ChordQuality::Minor7Flat5),
        _ => None,
    }
}

fn root_slug(root: u8) -> &'static str {
    match root % 12 {
        0 => "c",
        1 => "cs",
        2 => "d",
        3 => "ds",
        4 => "e",
        5 => "f",
        6 => "fs",
        7 => "g",
        8 => "gs",
        9 => "a",
        10 => "as",
        _ => "b",
    }
}

fn format_symbol(root: u8, quality: ChordQuality) -> String {
    format!(
        "{}{}",
        pitch_class_name(root, EnharmonicSpelling::Sharp),
        quality.suffix()
    )
}

fn movable_base(root: u8, open_pc: u8) -> u8 {
    let offset = (root + 12 - open_pc) % 12;
    if offset == 0 { 12 } else { offset }
}

type OpenChordSpec = (
    &'static str,
    &'static str,
    u8,
    [Option<u8>; 6],
    [u8; 6],
    Option<u8>,
);

fn push_open_voicings(out: &mut Vec<GuitarChordVoicing>) {
    let specs: [OpenChordSpec; 28] = [
        (
            "open_c_maj",
            "C",
            0,
            [None, Some(3), Some(2), Some(0), Some(1), Some(0)],
            [0, 3, 2, 0, 1, 0],
            None,
        ),
        (
            "open_d_maj",
            "D",
            2,
            [None, None, Some(0), Some(2), Some(3), Some(2)],
            [0, 0, 0, 1, 3, 2],
            None,
        ),
        (
            "open_e_maj",
            "E",
            4,
            [Some(0), Some(2), Some(2), Some(1), Some(0), Some(0)],
            [0, 2, 3, 1, 0, 0],
            None,
        ),
        (
            "open_g_maj",
            "G",
            7,
            [Some(3), Some(2), Some(0), Some(0), Some(0), Some(3)],
            [2, 1, 0, 0, 0, 3],
            None,
        ),
        (
            "open_a_maj",
            "A",
            9,
            [None, Some(0), Some(2), Some(2), Some(2), Some(0)],
            [0, 0, 1, 2, 3, 0],
            None,
        ),
        (
            "open_a_min",
            "Am",
            9,
            [None, Some(0), Some(2), Some(2), Some(1), Some(0)],
            [0, 0, 2, 3, 1, 0],
            None,
        ),
        (
            "open_d_min",
            "Dm",
            2,
            [None, None, Some(0), Some(2), Some(3), Some(1)],
            [0, 0, 0, 2, 3, 1],
            None,
        ),
        (
            "open_e_min",
            "Em",
            4,
            [Some(0), Some(2), Some(2), Some(0), Some(0), Some(0)],
            [0, 2, 3, 0, 0, 0],
            None,
        ),
        (
            "open_c_7",
            "C7",
            0,
            [None, Some(3), Some(2), Some(3), Some(1), Some(0)],
            [0, 3, 2, 4, 1, 0],
            None,
        ),
        (
            "open_d_7",
            "D7",
            2,
            [None, None, Some(0), Some(2), Some(1), Some(2)],
            [0, 0, 0, 2, 1, 3],
            None,
        ),
        (
            "open_e_7",
            "E7",
            4,
            [Some(0), Some(2), Some(0), Some(1), Some(0), Some(0)],
            [0, 2, 0, 1, 0, 0],
            None,
        ),
        (
            "open_g_7",
            "G7",
            7,
            [Some(3), Some(2), Some(0), Some(0), Some(0), Some(1)],
            [3, 2, 0, 0, 0, 1],
            None,
        ),
        (
            "open_a_7",
            "A7",
            9,
            [None, Some(0), Some(2), Some(0), Some(2), Some(0)],
            [0, 0, 2, 0, 3, 0],
            None,
        ),
        (
            "open_b_7",
            "B7",
            11,
            [None, Some(2), Some(1), Some(2), Some(0), Some(2)],
            [0, 2, 1, 3, 0, 4],
            None,
        ),
        (
            "open_c_maj7",
            "Cmaj7",
            0,
            [None, Some(3), Some(2), Some(0), Some(0), Some(0)],
            [0, 3, 2, 0, 0, 0],
            None,
        ),
        (
            "open_d_maj7",
            "Dmaj7",
            2,
            [None, None, Some(0), Some(2), Some(2), Some(2)],
            [0, 0, 0, 1, 1, 1],
            Some(2),
        ),
        (
            "open_e_maj7",
            "Emaj7",
            4,
            [Some(0), Some(2), Some(1), Some(1), Some(0), Some(0)],
            [0, 3, 1, 2, 0, 0],
            None,
        ),
        (
            "open_f_maj7",
            "Fmaj7",
            5,
            [None, None, Some(3), Some(2), Some(1), Some(0)],
            [0, 0, 3, 2, 1, 0],
            None,
        ),
        (
            "open_g_maj7",
            "Gmaj7",
            7,
            [Some(3), Some(2), Some(0), Some(0), Some(0), Some(2)],
            [3, 2, 0, 0, 0, 1],
            None,
        ),
        (
            "open_a_maj7",
            "Amaj7",
            9,
            [None, Some(0), Some(2), Some(1), Some(2), Some(0)],
            [0, 0, 2, 1, 3, 0],
            None,
        ),
        (
            "open_a_min7",
            "Am7",
            9,
            [None, Some(0), Some(2), Some(0), Some(1), Some(0)],
            [0, 0, 2, 0, 1, 0],
            None,
        ),
        (
            "open_d_min7",
            "Dm7",
            2,
            [None, None, Some(0), Some(2), Some(1), Some(1)],
            [0, 0, 0, 2, 1, 1],
            Some(1),
        ),
        (
            "open_e_min7",
            "Em7",
            4,
            [Some(0), Some(2), Some(0), Some(0), Some(0), Some(0)],
            [0, 2, 0, 0, 0, 0],
            None,
        ),
        (
            "open_d_sus2",
            "Dsus2",
            2,
            [None, None, Some(0), Some(2), Some(3), Some(0)],
            [0, 0, 0, 1, 3, 0],
            None,
        ),
        (
            "open_a_sus2",
            "Asus2",
            9,
            [None, Some(0), Some(2), Some(2), Some(0), Some(0)],
            [0, 0, 1, 2, 0, 0],
            None,
        ),
        (
            "open_d_sus4",
            "Dsus4",
            2,
            [None, None, Some(0), Some(2), Some(3), Some(3)],
            [0, 0, 0, 1, 3, 4],
            None,
        ),
        (
            "open_a_sus4",
            "Asus4",
            9,
            [None, Some(0), Some(2), Some(2), Some(3), Some(0)],
            [0, 0, 1, 2, 3, 0],
            None,
        ),
        (
            "open_e_sus4",
            "Esus4",
            4,
            [Some(0), Some(2), Some(2), Some(2), Some(0), Some(0)],
            [0, 2, 3, 4, 0, 0],
            None,
        ),
    ];

    for (id, symbol, root_pitch_class, frets, fingers, barre_fret) in specs {
        out.push(GuitarChordVoicing {
            id: id.to_string(),
            symbol: symbol.to_string(),
            root_pitch_class,
            base_fret: 0,
            frets: frets.to_vec(),
            fingers: fingers.to_vec(),
            barre_fret,
        });
    }
}

fn push_caged_and_movable_guitar_voicings(out: &mut Vec<GuitarChordVoicing>) {
    for root in 0u8..12 {
        let slug = root_slug(root);
        let e_base = movable_base(root, 4);
        let a_base = movable_base(root, 9);
        let c_base = if root == 0 { 12 } else { root };
        let g_base = movable_base(root, 7);
        let d_base = movable_base(root, 2);

        out.push(GuitarChordVoicing {
            id: format!("caged_e_{slug}_maj"),
            symbol: format_symbol(root, ChordQuality::Major),
            root_pitch_class: root,
            base_fret: e_base,
            frets: vec![
                Some(e_base),
                Some(e_base + 2),
                Some(e_base + 2),
                Some(e_base + 1),
                Some(e_base),
                Some(e_base),
            ],
            fingers: vec![1, 3, 4, 2, 1, 1],
            barre_fret: Some(e_base),
        });

        out.push(GuitarChordVoicing {
            id: format!("caged_a_{slug}_maj"),
            symbol: format_symbol(root, ChordQuality::Major),
            root_pitch_class: root,
            base_fret: a_base,
            frets: vec![
                None,
                Some(a_base),
                Some(a_base + 2),
                Some(a_base + 2),
                Some(a_base + 2),
                Some(a_base),
            ],
            fingers: vec![0, 1, 2, 3, 4, 1],
            barre_fret: Some(a_base),
        });

        out.push(GuitarChordVoicing {
            id: format!("caged_c_{slug}_maj"),
            symbol: format_symbol(root, ChordQuality::Major),
            root_pitch_class: root,
            base_fret: c_base,
            frets: vec![
                None,
                Some(c_base + 3),
                Some(c_base + 2),
                Some(c_base),
                Some(c_base + 1),
                Some(c_base),
            ],
            fingers: vec![0, 4, 3, 1, 2, 1],
            barre_fret: Some(c_base),
        });

        out.push(GuitarChordVoicing {
            id: format!("caged_g_{slug}_maj"),
            symbol: format_symbol(root, ChordQuality::Major),
            root_pitch_class: root,
            base_fret: g_base,
            frets: vec![
                None,
                None,
                Some(g_base),
                Some(g_base),
                Some(g_base),
                Some(g_base + 3),
            ],
            fingers: vec![0, 0, 1, 1, 1, 4],
            barre_fret: Some(g_base),
        });

        out.push(GuitarChordVoicing {
            id: format!("caged_d_{slug}_maj"),
            symbol: format_symbol(root, ChordQuality::Major),
            root_pitch_class: root,
            base_fret: d_base,
            frets: vec![
                None,
                None,
                Some(d_base),
                Some(d_base + 2),
                Some(d_base + 3),
                Some(d_base + 2),
            ],
            fingers: vec![0, 0, 1, 2, 4, 3],
            barre_fret: None,
        });

        out.push(GuitarChordVoicing {
            id: format!("barre_e_{slug}_min"),
            symbol: format_symbol(root, ChordQuality::Minor),
            root_pitch_class: root,
            base_fret: e_base,
            frets: vec![
                Some(e_base),
                Some(e_base + 2),
                Some(e_base + 2),
                Some(e_base),
                Some(e_base),
                Some(e_base),
            ],
            fingers: vec![1, 3, 4, 1, 1, 1],
            barre_fret: Some(e_base),
        });

        out.push(GuitarChordVoicing {
            id: format!("barre_a_{slug}_min"),
            symbol: format_symbol(root, ChordQuality::Minor),
            root_pitch_class: root,
            base_fret: a_base,
            frets: vec![
                None,
                Some(a_base),
                Some(a_base + 2),
                Some(a_base + 2),
                Some(a_base + 1),
                Some(a_base),
            ],
            fingers: vec![0, 1, 3, 4, 2, 1],
            barre_fret: Some(a_base),
        });

        out.push(GuitarChordVoicing {
            id: format!("barre_e_{slug}_dom7"),
            symbol: format_symbol(root, ChordQuality::Dominant7),
            root_pitch_class: root,
            base_fret: e_base,
            frets: vec![
                Some(e_base),
                Some(e_base + 2),
                Some(e_base),
                Some(e_base + 1),
                Some(e_base),
                Some(e_base),
            ],
            fingers: vec![1, 3, 1, 2, 1, 1],
            barre_fret: Some(e_base),
        });

        out.push(GuitarChordVoicing {
            id: format!("barre_a_{slug}_dom7"),
            symbol: format_symbol(root, ChordQuality::Dominant7),
            root_pitch_class: root,
            base_fret: a_base,
            frets: vec![
                None,
                Some(a_base),
                Some(a_base + 2),
                Some(a_base),
                Some(a_base + 2),
                Some(a_base),
            ],
            fingers: vec![0, 1, 3, 1, 4, 1],
            barre_fret: Some(a_base),
        });

        out.push(GuitarChordVoicing {
            id: format!("movable_e_{slug}_maj7"),
            symbol: format_symbol(root, ChordQuality::Major7),
            root_pitch_class: root,
            base_fret: e_base,
            frets: vec![
                Some(e_base),
                None,
                Some(e_base + 1),
                Some(e_base + 1),
                Some(e_base),
                None,
            ],
            fingers: vec![1, 0, 3, 4, 2, 0],
            barre_fret: None,
        });

        out.push(GuitarChordVoicing {
            id: format!("barre_a_{slug}_maj7"),
            symbol: format_symbol(root, ChordQuality::Major7),
            root_pitch_class: root,
            base_fret: a_base,
            frets: vec![
                None,
                Some(a_base),
                Some(a_base + 2),
                Some(a_base + 1),
                Some(a_base + 2),
                Some(a_base),
            ],
            fingers: vec![0, 1, 3, 2, 4, 1],
            barre_fret: Some(a_base),
        });

        out.push(GuitarChordVoicing {
            id: format!("barre_e_{slug}_min7"),
            symbol: format_symbol(root, ChordQuality::Minor7),
            root_pitch_class: root,
            base_fret: e_base,
            frets: vec![
                Some(e_base),
                Some(e_base + 2),
                Some(e_base),
                Some(e_base),
                Some(e_base),
                Some(e_base),
            ],
            fingers: vec![1, 3, 1, 1, 1, 1],
            barre_fret: Some(e_base),
        });

        out.push(GuitarChordVoicing {
            id: format!("barre_a_{slug}_min7"),
            symbol: format_symbol(root, ChordQuality::Minor7),
            root_pitch_class: root,
            base_fret: a_base,
            frets: vec![
                None,
                Some(a_base),
                Some(a_base + 2),
                Some(a_base),
                Some(a_base + 1),
                Some(a_base),
            ],
            fingers: vec![0, 1, 3, 1, 2, 1],
            barre_fret: Some(a_base),
        });

        out.push(GuitarChordVoicing {
            id: format!("power_e_{slug}_5"),
            symbol: format_symbol(root, ChordQuality::Power5),
            root_pitch_class: root,
            base_fret: e_base,
            frets: vec![
                Some(e_base),
                Some(e_base + 2),
                Some(e_base + 2),
                None,
                None,
                None,
            ],
            fingers: vec![1, 3, 4, 0, 0, 0],
            barre_fret: None,
        });

        out.push(GuitarChordVoicing {
            id: format!("barre_a_{slug}_sus4"),
            symbol: format_symbol(root, ChordQuality::Sus4),
            root_pitch_class: root,
            base_fret: a_base,
            frets: vec![
                None,
                Some(a_base),
                Some(a_base + 2),
                Some(a_base + 2),
                Some(a_base + 3),
                Some(a_base),
            ],
            fingers: vec![0, 1, 2, 3, 4, 1],
            barre_fret: Some(a_base),
        });
    }
}

fn push_bass_four_voicings(out: &mut Vec<GuitarChordVoicing>) {
    for root in 0u8..12 {
        let slug = root_slug(root);
        let base = movable_base(root, 4);

        out.push(GuitarChordVoicing {
            id: format!("bass4_{slug}_maj"),
            symbol: format_symbol(root, ChordQuality::Major),
            root_pitch_class: root,
            base_fret: base,
            frets: vec![Some(base), Some(base + 2), None, Some(base + 1)],
            fingers: vec![1, 3, 0, 2],
            barre_fret: None,
        });

        out.push(GuitarChordVoicing {
            id: format!("bass4_{slug}_min"),
            symbol: format_symbol(root, ChordQuality::Minor),
            root_pitch_class: root,
            base_fret: base,
            frets: vec![Some(base), Some(base + 2), None, Some(base)],
            fingers: vec![1, 3, 0, 1],
            barre_fret: Some(base),
        });

        out.push(GuitarChordVoicing {
            id: format!("bass4_{slug}_dom7"),
            symbol: format_symbol(root, ChordQuality::Dominant7),
            root_pitch_class: root,
            base_fret: base,
            frets: vec![Some(base), None, Some(base), Some(base + 1)],
            fingers: vec![1, 0, 1, 2],
            barre_fret: Some(base),
        });
    }
}

pub fn factory_chord_voicings() -> Vec<GuitarChordVoicing> {
    let mut voicings = Vec::with_capacity(244);
    push_open_voicings(&mut voicings);
    push_caged_and_movable_guitar_voicings(&mut voicings);
    push_bass_four_voicings(&mut voicings);
    voicings
}

pub fn find_voicings_by_symbol(symbol: &str) -> Vec<GuitarChordVoicing> {
    factory_chord_voicings()
        .into_iter()
        .filter(|v| v.symbol == symbol)
        .collect()
}

pub fn find_voicings_by_root(root_pitch_class: u8) -> Vec<GuitarChordVoicing> {
    let target = root_pitch_class % 12;
    factory_chord_voicings()
        .into_iter()
        .filter(|v| v.root_pitch_class == target)
        .collect()
}

pub fn find_voicings_for_string_count(string_count: usize) -> Vec<GuitarChordVoicing> {
    factory_chord_voicings()
        .into_iter()
        .filter(|v| v.frets.len() == string_count)
        .collect()
}
