use serde::{Deserialize, Serialize};

use super::{
    GuitarModelError, MAX_CAPO_FRET, MAX_GUITAR_FRETS, MAX_GUITAR_STRINGS, MAX_MIDI_PITCH,
    MIN_GUITAR_STRINGS,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum InstrumentStringKind {
    GuitarSix,
    GuitarSeven,
    GuitarEight,
    BassFour,
    BassFive,
    BassSix,
}

impl InstrumentStringKind {
    pub const fn string_count(self) -> usize {
        match self {
            Self::GuitarSix | Self::BassSix => 6,
            Self::GuitarSeven => 7,
            Self::GuitarEight => 8,
            Self::BassFour => 4,
            Self::BassFive => 5,
        }
    }

    pub const fn is_bass(self) -> bool {
        matches!(self, Self::BassFour | Self::BassFive | Self::BassSix)
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::GuitarSix => "六弦吉他",
            Self::GuitarSeven => "七弦吉他",
            Self::GuitarEight => "八弦吉他",
            Self::BassFour => "四弦贝斯",
            Self::BassFive => "五弦贝斯",
            Self::BassSix => "六弦贝斯",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum GuitarTuningPreset {
    StandardSix,
    DropD,
    Dadgad,
    OpenG,
    OpenD,
    HalfStepDown,
    SevenStringStandard,
    SevenStringDropA,
    EightStringStandard,
    BassFourStandard,
    BassFiveStandard,
    BassSixStandard,
}

impl GuitarTuningPreset {
    pub const ALL: [Self; 12] = [
        Self::StandardSix,
        Self::DropD,
        Self::Dadgad,
        Self::OpenG,
        Self::OpenD,
        Self::HalfStepDown,
        Self::SevenStringStandard,
        Self::SevenStringDropA,
        Self::EightStringStandard,
        Self::BassFourStandard,
        Self::BassFiveStandard,
        Self::BassSixStandard,
    ];

    pub const fn kind(self) -> InstrumentStringKind {
        match self {
            Self::StandardSix
            | Self::DropD
            | Self::Dadgad
            | Self::OpenG
            | Self::OpenD
            | Self::HalfStepDown => InstrumentStringKind::GuitarSix,
            Self::SevenStringStandard | Self::SevenStringDropA => InstrumentStringKind::GuitarSeven,
            Self::EightStringStandard => InstrumentStringKind::GuitarEight,
            Self::BassFourStandard => InstrumentStringKind::BassFour,
            Self::BassFiveStandard => InstrumentStringKind::BassFive,
            Self::BassSixStandard => InstrumentStringKind::BassSix,
        }
    }

    pub const fn name_zh(self) -> &'static str {
        match self {
            Self::StandardSix => "标准六弦",
            Self::DropD => "降 D 六弦",
            Self::Dadgad => "DADGAD 调弦",
            Self::OpenG => "开放 G 调弦",
            Self::OpenD => "开放 D 调弦",
            Self::HalfStepDown => "降半音六弦",
            Self::SevenStringStandard => "标准七弦",
            Self::SevenStringDropA => "降 A 七弦",
            Self::EightStringStandard => "标准八弦",
            Self::BassFourStandard => "标准四弦贝斯",
            Self::BassFiveStandard => "标准五弦贝斯",
            Self::BassSixStandard => "标准六弦贝斯",
        }
    }

    pub fn open_midi_pitches(self) -> Vec<u8> {
        match self {
            Self::StandardSix => vec![40, 45, 50, 55, 59, 64],
            Self::DropD => vec![38, 45, 50, 55, 59, 64],
            Self::Dadgad => vec![38, 45, 50, 55, 57, 62],
            Self::OpenG => vec![38, 43, 50, 55, 59, 62],
            Self::OpenD => vec![38, 45, 50, 54, 57, 62],
            Self::HalfStepDown => vec![39, 44, 49, 54, 58, 63],
            Self::SevenStringStandard => vec![35, 40, 45, 50, 55, 59, 64],
            Self::SevenStringDropA => vec![33, 40, 45, 50, 55, 59, 64],
            Self::EightStringStandard => vec![30, 35, 40, 45, 50, 55, 59, 64],
            Self::BassFourStandard => vec![28, 33, 38, 43],
            Self::BassFiveStandard => vec![23, 28, 33, 38, 43],
            Self::BassSixStandard => vec![23, 28, 33, 38, 43, 48],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FretPosition {
    pub string_index: u8,
    pub fret: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StringTuningProfile {
    pub kind: InstrumentStringKind,
    pub preset: Option<GuitarTuningPreset>,
    pub name_zh: String,
    pub open_midi_pitches: Vec<u8>,
    pub fret_count: u8,
    pub capo_fret: u8,
}

impl StringTuningProfile {
    pub fn from_preset(preset: GuitarTuningPreset) -> Self {
        Self {
            kind: preset.kind(),
            preset: Some(preset),
            name_zh: preset.name_zh().to_string(),
            open_midi_pitches: preset.open_midi_pitches(),
            fret_count: MAX_GUITAR_FRETS,
            capo_fret: 0,
        }
    }

    pub fn custom(
        kind: InstrumentStringKind,
        name_zh: impl Into<String>,
        open_midi_pitches: Vec<u8>,
        fret_count: u8,
        capo_fret: u8,
    ) -> Result<Self, GuitarModelError> {
        let profile = Self {
            kind,
            preset: None,
            name_zh: name_zh.into(),
            open_midi_pitches,
            fret_count,
            capo_fret,
        };
        profile.validate()?;
        Ok(profile)
    }

    pub fn with_capo(&self, capo_fret: u8) -> Result<Self, GuitarModelError> {
        let mut cloned = self.clone();
        cloned.capo_fret = capo_fret;
        cloned.validate()?;
        Ok(cloned)
    }

    pub fn with_fret_count(&self, fret_count: u8) -> Result<Self, GuitarModelError> {
        let mut cloned = self.clone();
        cloned.fret_count = fret_count;
        cloned.validate()?;
        Ok(cloned)
    }

    pub fn string_count(&self) -> usize {
        self.open_midi_pitches.len()
    }

    pub fn effective_open_pitch(&self, string_index: usize) -> Option<u8> {
        let open = *self.open_midi_pitches.get(string_index)?;
        let pitch = open.checked_add(self.capo_fret)?;
        (pitch <= MAX_MIDI_PITCH).then_some(pitch)
    }

    pub fn pitch_at(&self, pos: FretPosition) -> Option<u8> {
        let open = *self.open_midi_pitches.get(usize::from(pos.string_index))?;
        if pos.fret > self.fret_count {
            return None;
        }
        let sounding_fret = if pos.fret == 0 {
            self.capo_fret
        } else if pos.fret < self.capo_fret {
            return None;
        } else {
            pos.fret
        };
        let pitch = open.checked_add(sounding_fret)?;
        (pitch <= MAX_MIDI_PITCH).then_some(pitch)
    }

    pub fn pitch_at_capo_relative(&self, string_index: u8, relative_fret: u8) -> Option<u8> {
        let abs_fret = self.capo_fret.checked_add(relative_fret)?;
        if abs_fret > self.fret_count {
            return None;
        }
        let open = *self.open_midi_pitches.get(usize::from(string_index))?;
        let pitch = open.checked_add(abs_fret)?;
        (pitch <= MAX_MIDI_PITCH).then_some(pitch)
    }

    pub fn positions_for_pitch(&self, midi_pitch: u8) -> Vec<FretPosition> {
        if midi_pitch > MAX_MIDI_PITCH {
            return Vec::new();
        }
        let mut positions = Vec::new();
        for (idx, &open) in self.open_midi_pitches.iter().enumerate() {
            let Ok(string_index) = u8::try_from(idx) else {
                continue;
            };
            let Some(effective_open) = open.checked_add(self.capo_fret) else {
                continue;
            };
            if midi_pitch == effective_open {
                positions.push(FretPosition {
                    string_index,
                    fret: 0,
                });
            } else if midi_pitch > effective_open {
                let fret = midi_pitch - open;
                if fret <= self.fret_count {
                    positions.push(FretPosition { string_index, fret });
                }
            }
        }
        positions
    }

    pub fn validate(&self) -> Result<(), GuitarModelError> {
        if self.name_zh.trim().is_empty() {
            return Err(GuitarModelError::EmptyTuningName);
        }
        let count = self.open_midi_pitches.len();
        if !(MIN_GUITAR_STRINGS..=MAX_GUITAR_STRINGS).contains(&count) {
            return Err(GuitarModelError::InvalidStringCount {
                count,
                min: MIN_GUITAR_STRINGS,
                max: MAX_GUITAR_STRINGS,
            });
        }
        let expected = self.kind.string_count();
        if count != expected {
            return Err(GuitarModelError::StringCountKindMismatch {
                kind: self.kind,
                expected,
                actual: count,
            });
        }
        for (string_index, &pitch) in self.open_midi_pitches.iter().enumerate() {
            if pitch > MAX_MIDI_PITCH {
                return Err(GuitarModelError::InvalidOpenPitch {
                    string_index,
                    pitch,
                });
            }
        }
        if self.fret_count == 0 || self.fret_count > MAX_GUITAR_FRETS {
            return Err(GuitarModelError::InvalidFretCount {
                fret_count: self.fret_count,
                max: MAX_GUITAR_FRETS,
            });
        }
        if self.capo_fret > MAX_CAPO_FRET || self.capo_fret > self.fret_count {
            return Err(GuitarModelError::InvalidCapoFret {
                capo_fret: self.capo_fret,
                max_capo: MAX_CAPO_FRET,
                fret_count: self.fret_count,
            });
        }
        Ok(())
    }
}
