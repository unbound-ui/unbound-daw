use std::fmt;

use serde::{Deserialize, Serialize};

pub const ALL_FILM_FRAME_RATES: [FilmFrameRate; 9] = [
    FilmFrameRate::Fps23_976,
    FilmFrameRate::Fps24,
    FilmFrameRate::Fps25,
    FilmFrameRate::Fps29_97Drop,
    FilmFrameRate::Fps29_97NonDrop,
    FilmFrameRate::Fps30,
    FilmFrameRate::Fps50,
    FilmFrameRate::Fps59_94,
    FilmFrameRate::Fps60,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilmFrameRate {
    Fps23_976,
    Fps24,
    Fps25,
    Fps29_97Drop,
    Fps29_97NonDrop,
    Fps30,
    Fps50,
    Fps59_94,
    Fps60,
}

impl FilmFrameRate {
    pub const fn all() -> [Self; 9] {
        ALL_FILM_FRAME_RATES
    }

    pub const fn rate_numerator(self) -> u128 {
        match self {
            Self::Fps23_976 => 24_000,
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29_97Drop | Self::Fps29_97NonDrop => 30_000,
            Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps59_94 => 60_000,
            Self::Fps60 => 60,
        }
    }

    pub const fn rate_denominator(self) -> u128 {
        match self {
            Self::Fps23_976 | Self::Fps29_97Drop | Self::Fps29_97NonDrop | Self::Fps59_94 => 1_001,
            Self::Fps24 | Self::Fps25 | Self::Fps30 | Self::Fps50 | Self::Fps60 => 1,
        }
    }

    pub const fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps23_976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29_97Drop | Self::Fps29_97NonDrop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps59_94 | Self::Fps60 => 60,
        }
    }

    pub const fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps29_97Drop)
    }

    pub const fn is_pulldown(self) -> bool {
        matches!(
            self,
            Self::Fps23_976 | Self::Fps29_97Drop | Self::Fps29_97NonDrop | Self::Fps59_94
        )
    }

    pub const fn frames_per_day(self) -> u64 {
        match self {
            Self::Fps29_97Drop => 2_589_408,
            _ => 24_u64 * 3_600_u64 * (self.nominal_fps() as u64),
        }
    }

    pub const fn frame_separator(self) -> char {
        if self.is_drop_frame() { ';' } else { ':' }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Fps23_976 => "23.976",
            Self::Fps24 => "24",
            Self::Fps25 => "25",
            Self::Fps29_97Drop => "29.97 DF",
            Self::Fps29_97NonDrop => "29.97 NDF",
            Self::Fps30 => "30",
            Self::Fps50 => "50",
            Self::Fps59_94 => "59.94",
            Self::Fps60 => "60",
        }
    }
}

impl fmt::Display for FilmFrameRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubframeMode {
    Bit80,
    Hundred,
}

impl SubframeMode {
    pub const fn subframes_per_frame(self) -> u8 {
        match self {
            Self::Bit80 => 80,
            Self::Hundred => 100,
        }
    }
}
