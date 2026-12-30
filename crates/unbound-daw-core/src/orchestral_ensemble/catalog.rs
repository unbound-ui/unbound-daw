use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::state::OrchestralEnsembleError;

pub const MAX_MIDI_PITCH: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum InstrumentFamily {
    Strings,
    Woodwinds,
    Brass,
    Percussion,
}

impl InstrumentFamily {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Strings => "弦乐组",
            Self::Woodwinds => "木管组",
            Self::Brass => "铜管组",
            Self::Percussion => "打击乐组",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PitchZoneStatus {
    OutOfRangeLow,
    ExtremeLowWarning,
    Safe,
    ExtremeHighWarning,
    OutOfRangeHigh,
}

impl PitchZoneStatus {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::OutOfRangeLow => "低于可演奏下限",
            Self::ExtremeLowWarning => "极低音域警示",
            Self::Safe => "安全演奏音域",
            Self::ExtremeHighWarning => "极高音域警示",
            Self::OutOfRangeHigh => "超出可演奏上限",
        }
    }

    pub fn is_playable(self) -> bool {
        !matches!(self, Self::OutOfRangeLow | Self::OutOfRangeHigh)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstrumentRangeSpec {
    pub id: String,
    pub display_name_zh: String,
    pub family: InstrumentFamily,
    pub playable_min: u8,
    pub safe_min: u8,
    pub safe_max: u8,
    pub playable_max: u8,
    pub transposition_semitones: i8,
    pub default_players: u8,
    pub default_desks: u8,
}

impl InstrumentRangeSpec {
    pub fn classify_sounding_pitch(&self, sounding_pitch: u8) -> PitchZoneStatus {
        if sounding_pitch < self.playable_min {
            PitchZoneStatus::OutOfRangeLow
        } else if sounding_pitch < self.safe_min {
            PitchZoneStatus::ExtremeLowWarning
        } else if sounding_pitch <= self.safe_max {
            PitchZoneStatus::Safe
        } else if sounding_pitch <= self.playable_max {
            PitchZoneStatus::ExtremeHighWarning
        } else {
            PitchZoneStatus::OutOfRangeHigh
        }
    }

    pub fn written_to_sounding(&self, written_pitch: u8) -> Result<u8, OrchestralEnsembleError> {
        if written_pitch > MAX_MIDI_PITCH {
            return Err(OrchestralEnsembleError::InvalidMidiPitch {
                pitch: written_pitch,
            });
        }
        let computed = i16::from(written_pitch) + i16::from(self.transposition_semitones);
        if !(0..=i16::from(MAX_MIDI_PITCH)).contains(&computed) {
            return Err(OrchestralEnsembleError::TranspositionOutOfBounds {
                instrument_id: self.id.clone(),
                input_pitch: written_pitch,
                transposition_semitones: self.transposition_semitones,
                computed_pitch: computed,
            });
        }
        u8::try_from(computed).map_err(|_| OrchestralEnsembleError::TranspositionOutOfBounds {
            instrument_id: self.id.clone(),
            input_pitch: written_pitch,
            transposition_semitones: self.transposition_semitones,
            computed_pitch: computed,
        })
    }

    pub fn sounding_to_written(&self, sounding_pitch: u8) -> Result<u8, OrchestralEnsembleError> {
        if sounding_pitch > MAX_MIDI_PITCH {
            return Err(OrchestralEnsembleError::InvalidMidiPitch {
                pitch: sounding_pitch,
            });
        }
        let computed = i16::from(sounding_pitch) - i16::from(self.transposition_semitones);
        if !(0..=i16::from(MAX_MIDI_PITCH)).contains(&computed) {
            return Err(OrchestralEnsembleError::TranspositionOutOfBounds {
                instrument_id: self.id.clone(),
                input_pitch: sounding_pitch,
                transposition_semitones: -self.transposition_semitones,
                computed_pitch: computed,
            });
        }
        u8::try_from(computed).map_err(|_| OrchestralEnsembleError::TranspositionOutOfBounds {
            instrument_id: self.id.clone(),
            input_pitch: sounding_pitch,
            transposition_semitones: -self.transposition_semitones,
            computed_pitch: computed,
        })
    }
}

struct CatalogSeed {
    id: &'static str,
    display_name_zh: &'static str,
    family: InstrumentFamily,
    playable_min: u8,
    safe_min: u8,
    safe_max: u8,
    playable_max: u8,
    transposition_semitones: i8,
    default_players: u8,
    default_desks: u8,
}

impl From<CatalogSeed> for InstrumentRangeSpec {
    fn from(seed: CatalogSeed) -> Self {
        Self {
            id: seed.id.to_owned(),
            display_name_zh: seed.display_name_zh.to_owned(),
            family: seed.family,
            playable_min: seed.playable_min,
            safe_min: seed.safe_min,
            safe_max: seed.safe_max,
            playable_max: seed.playable_max,
            transposition_semitones: seed.transposition_semitones,
            default_players: seed.default_players,
            default_desks: seed.default_desks,
        }
    }
}

fn build_builtin_catalog() -> Vec<InstrumentRangeSpec> {
    let seeds = [
        CatalogSeed {
            id: "violin_1",
            display_name_zh: "第一小提琴",
            family: InstrumentFamily::Strings,
            playable_min: 55,
            safe_min: 55,
            safe_max: 93,
            playable_max: 103,
            transposition_semitones: 0,
            default_players: 14,
            default_desks: 7,
        },
        CatalogSeed {
            id: "violin_2",
            display_name_zh: "第二小提琴",
            family: InstrumentFamily::Strings,
            playable_min: 55,
            safe_min: 55,
            safe_max: 88,
            playable_max: 100,
            transposition_semitones: 0,
            default_players: 12,
            default_desks: 6,
        },
        CatalogSeed {
            id: "viola",
            display_name_zh: "中提琴",
            family: InstrumentFamily::Strings,
            playable_min: 48,
            safe_min: 48,
            safe_max: 81,
            playable_max: 91,
            transposition_semitones: 0,
            default_players: 10,
            default_desks: 5,
        },
        CatalogSeed {
            id: "cello",
            display_name_zh: "大提琴",
            family: InstrumentFamily::Strings,
            playable_min: 36,
            safe_min: 36,
            safe_max: 72,
            playable_max: 81,
            transposition_semitones: 0,
            default_players: 8,
            default_desks: 4,
        },
        CatalogSeed {
            id: "contrabass",
            display_name_zh: "低音提琴",
            family: InstrumentFamily::Strings,
            playable_min: 28,
            safe_min: 28,
            safe_max: 55,
            playable_max: 67,
            transposition_semitones: -12,
            default_players: 6,
            default_desks: 3,
        },
        CatalogSeed {
            id: "harp",
            display_name_zh: "竖琴",
            family: InstrumentFamily::Strings,
            playable_min: 24,
            safe_min: 31,
            safe_max: 96,
            playable_max: 103,
            transposition_semitones: 0,
            default_players: 1,
            default_desks: 1,
        },
        CatalogSeed {
            id: "piccolo",
            display_name_zh: "短笛",
            family: InstrumentFamily::Woodwinds,
            playable_min: 74,
            safe_min: 76,
            safe_max: 103,
            playable_max: 108,
            transposition_semitones: 12,
            default_players: 1,
            default_desks: 1,
        },
        CatalogSeed {
            id: "flute",
            display_name_zh: "长笛",
            family: InstrumentFamily::Woodwinds,
            playable_min: 60,
            safe_min: 62,
            safe_max: 93,
            playable_max: 98,
            transposition_semitones: 0,
            default_players: 2,
            default_desks: 2,
        },
        CatalogSeed {
            id: "oboe",
            display_name_zh: "双簧管",
            family: InstrumentFamily::Woodwinds,
            playable_min: 58,
            safe_min: 60,
            safe_max: 86,
            playable_max: 91,
            transposition_semitones: 0,
            default_players: 2,
            default_desks: 2,
        },
        CatalogSeed {
            id: "english_horn",
            display_name_zh: "英国管",
            family: InstrumentFamily::Woodwinds,
            playable_min: 52,
            safe_min: 55,
            safe_max: 77,
            playable_max: 81,
            transposition_semitones: -7,
            default_players: 1,
            default_desks: 1,
        },
        CatalogSeed {
            id: "clarinet_bb",
            display_name_zh: "降B调单簧管",
            family: InstrumentFamily::Woodwinds,
            playable_min: 50,
            safe_min: 52,
            safe_max: 89,
            playable_max: 94,
            transposition_semitones: -2,
            default_players: 2,
            default_desks: 2,
        },
        CatalogSeed {
            id: "bass_clarinet",
            display_name_zh: "低音单簧管",
            family: InstrumentFamily::Woodwinds,
            playable_min: 34,
            safe_min: 38,
            safe_max: 72,
            playable_max: 77,
            transposition_semitones: -14,
            default_players: 1,
            default_desks: 1,
        },
        CatalogSeed {
            id: "bassoon",
            display_name_zh: "巴松",
            family: InstrumentFamily::Woodwinds,
            playable_min: 34,
            safe_min: 36,
            safe_max: 69,
            playable_max: 75,
            transposition_semitones: 0,
            default_players: 2,
            default_desks: 2,
        },
        CatalogSeed {
            id: "contrabassoon",
            display_name_zh: "低音巴松",
            family: InstrumentFamily::Woodwinds,
            playable_min: 22,
            safe_min: 24,
            safe_max: 53,
            playable_max: 58,
            transposition_semitones: -12,
            default_players: 1,
            default_desks: 1,
        },
        CatalogSeed {
            id: "french_horn_f",
            display_name_zh: "F调圆号",
            family: InstrumentFamily::Brass,
            playable_min: 35,
            safe_min: 41,
            safe_max: 72,
            playable_max: 77,
            transposition_semitones: -7,
            default_players: 4,
            default_desks: 4,
        },
        CatalogSeed {
            id: "trumpet_bb",
            display_name_zh: "降B调小号",
            family: InstrumentFamily::Brass,
            playable_min: 52,
            safe_min: 55,
            safe_max: 82,
            playable_max: 86,
            transposition_semitones: -2,
            default_players: 3,
            default_desks: 3,
        },
        CatalogSeed {
            id: "tenor_trombone",
            display_name_zh: "次中音长号",
            family: InstrumentFamily::Brass,
            playable_min: 40,
            safe_min: 43,
            safe_max: 70,
            playable_max: 77,
            transposition_semitones: 0,
            default_players: 2,
            default_desks: 2,
        },
        CatalogSeed {
            id: "bass_trombone",
            display_name_zh: "低音长号",
            family: InstrumentFamily::Brass,
            playable_min: 34,
            safe_min: 36,
            safe_max: 65,
            playable_max: 70,
            transposition_semitones: 0,
            default_players: 1,
            default_desks: 1,
        },
        CatalogSeed {
            id: "tuba",
            display_name_zh: "大号",
            family: InstrumentFamily::Brass,
            playable_min: 26,
            safe_min: 29,
            safe_max: 58,
            playable_max: 65,
            transposition_semitones: 0,
            default_players: 1,
            default_desks: 1,
        },
        CatalogSeed {
            id: "timpani",
            display_name_zh: "定音鼓",
            family: InstrumentFamily::Percussion,
            playable_min: 38,
            safe_min: 41,
            safe_max: 57,
            playable_max: 60,
            transposition_semitones: 0,
            default_players: 1,
            default_desks: 1,
        },
        CatalogSeed {
            id: "gran_cassa",
            display_name_zh: "管弦大鼓",
            family: InstrumentFamily::Percussion,
            playable_min: 24,
            safe_min: 28,
            safe_max: 40,
            playable_max: 48,
            transposition_semitones: 0,
            default_players: 1,
            default_desks: 1,
        },
        CatalogSeed {
            id: "snare_drum",
            display_name_zh: "小军鼓",
            family: InstrumentFamily::Percussion,
            playable_min: 36,
            safe_min: 38,
            safe_max: 50,
            playable_max: 60,
            transposition_semitones: 0,
            default_players: 1,
            default_desks: 1,
        },
        CatalogSeed {
            id: "cymbals",
            display_name_zh: "吊镲与碰镲",
            family: InstrumentFamily::Percussion,
            playable_min: 42,
            safe_min: 49,
            safe_max: 64,
            playable_max: 72,
            transposition_semitones: 0,
            default_players: 1,
            default_desks: 1,
        },
        CatalogSeed {
            id: "tam_tam",
            display_name_zh: "大锣",
            family: InstrumentFamily::Percussion,
            playable_min: 24,
            safe_min: 28,
            safe_max: 44,
            playable_max: 52,
            transposition_semitones: 0,
            default_players: 1,
            default_desks: 1,
        },
        CatalogSeed {
            id: "tubular_bells",
            display_name_zh: "管钟",
            family: InstrumentFamily::Percussion,
            playable_min: 60,
            safe_min: 60,
            safe_max: 77,
            playable_max: 79,
            transposition_semitones: 0,
            default_players: 1,
            default_desks: 1,
        },
        CatalogSeed {
            id: "celesta",
            display_name_zh: "钢片琴",
            family: InstrumentFamily::Percussion,
            playable_min: 60,
            safe_min: 60,
            safe_max: 103,
            playable_max: 108,
            transposition_semitones: 12,
            default_players: 1,
            default_desks: 1,
        },
    ];
    seeds.into_iter().map(InstrumentRangeSpec::from).collect()
}

static BUILTIN_CATALOG: OnceLock<Vec<InstrumentRangeSpec>> = OnceLock::new();

pub fn builtin_instrument_catalog() -> &'static [InstrumentRangeSpec] {
    BUILTIN_CATALOG
        .get_or_init(build_builtin_catalog)
        .as_slice()
}

pub fn find_instrument_spec(instrument_id: &str) -> Option<&'static InstrumentRangeSpec> {
    builtin_instrument_catalog()
        .iter()
        .find(|spec| spec.id == instrument_id)
}

pub fn instruments_by_family(family: InstrumentFamily) -> Vec<&'static InstrumentRangeSpec> {
    builtin_instrument_catalog()
        .iter()
        .filter(|spec| spec.family == family)
        .collect()
}
