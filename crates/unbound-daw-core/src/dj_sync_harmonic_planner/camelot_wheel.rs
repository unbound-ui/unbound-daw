use serde::{Deserialize, Serialize};

use crate::dj_sync_harmonic_planner::DjPlannerError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CamelotMode {
    MinorA,
    MajorB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CamelotKey {
    pub number: u8,
    pub mode: CamelotMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum HarmonicRelation {
    SameKey,
    AdjacentFifth,
    RelativeMajorMinor,
    EnergyBoost,
    Diagonal,
    Clash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonicMatchReport {
    pub score_0_to_100: u8,
    pub relation_code: HarmonicRelation,
    pub recommended_key_shift_semitones: i8,
    pub shifted_score_0_to_100: u8,
}

const STANDARD_MINOR_NAMES: [&str; 12] = [
    "Abm", "Ebm", "Bbm", "Fm", "Cm", "Gm", "Dm", "Am", "Em", "Bm", "F#m", "Dbm",
];

const STANDARD_MAJOR_NAMES: [&str; 12] = [
    "B", "F#", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E",
];

impl CamelotKey {
    pub fn new(number: u8, mode: CamelotMode) -> Result<Self, DjPlannerError> {
        if !(1..=12).contains(&number) {
            return Err(DjPlannerError::InvalidCamelotKey { number });
        }
        Ok(Self { number, mode })
    }

    #[must_use]
    pub fn all_keys() -> [Self; 24] {
        [
            Self {
                number: 1,
                mode: CamelotMode::MinorA,
            },
            Self {
                number: 2,
                mode: CamelotMode::MinorA,
            },
            Self {
                number: 3,
                mode: CamelotMode::MinorA,
            },
            Self {
                number: 4,
                mode: CamelotMode::MinorA,
            },
            Self {
                number: 5,
                mode: CamelotMode::MinorA,
            },
            Self {
                number: 6,
                mode: CamelotMode::MinorA,
            },
            Self {
                number: 7,
                mode: CamelotMode::MinorA,
            },
            Self {
                number: 8,
                mode: CamelotMode::MinorA,
            },
            Self {
                number: 9,
                mode: CamelotMode::MinorA,
            },
            Self {
                number: 10,
                mode: CamelotMode::MinorA,
            },
            Self {
                number: 11,
                mode: CamelotMode::MinorA,
            },
            Self {
                number: 12,
                mode: CamelotMode::MinorA,
            },
            Self {
                number: 1,
                mode: CamelotMode::MajorB,
            },
            Self {
                number: 2,
                mode: CamelotMode::MajorB,
            },
            Self {
                number: 3,
                mode: CamelotMode::MajorB,
            },
            Self {
                number: 4,
                mode: CamelotMode::MajorB,
            },
            Self {
                number: 5,
                mode: CamelotMode::MajorB,
            },
            Self {
                number: 6,
                mode: CamelotMode::MajorB,
            },
            Self {
                number: 7,
                mode: CamelotMode::MajorB,
            },
            Self {
                number: 8,
                mode: CamelotMode::MajorB,
            },
            Self {
                number: 9,
                mode: CamelotMode::MajorB,
            },
            Self {
                number: 10,
                mode: CamelotMode::MajorB,
            },
            Self {
                number: 11,
                mode: CamelotMode::MajorB,
            },
            Self {
                number: 12,
                mode: CamelotMode::MajorB,
            },
        ]
    }

    #[must_use]
    pub fn to_camelot_str(self) -> String {
        let letter = match self.mode {
            CamelotMode::MinorA => 'A',
            CamelotMode::MajorB => 'B',
        };
        format!("{}{}", self.number, letter)
    }

    pub fn from_camelot_str(raw: &str) -> Result<Self, DjPlannerError> {
        let trimmed = raw.trim().to_ascii_uppercase();
        if trimmed.len() < 2 || trimmed.len() > 3 {
            return Err(DjPlannerError::UnrecognizedKeyName(raw.to_string()));
        }
        let (num_part, mode_part) = trimmed.split_at(trimmed.len() - 1);
        let number: u8 = num_part
            .parse()
            .map_err(|_| DjPlannerError::UnrecognizedKeyName(raw.to_string()))?;
        let mode = match mode_part {
            "A" => CamelotMode::MinorA,
            "B" => CamelotMode::MajorB,
            _ => return Err(DjPlannerError::UnrecognizedKeyName(raw.to_string())),
        };
        Self::new(number, mode)
    }

    #[must_use]
    pub fn to_open_key(self) -> String {
        let open_num = ((self.number + 4) % 12) + 1;
        let letter = match self.mode {
            CamelotMode::MinorA => 'm',
            CamelotMode::MajorB => 'd',
        };
        format!("{open_num}{letter}")
    }

    pub fn from_open_key(raw: &str) -> Result<Self, DjPlannerError> {
        let trimmed = raw.trim().to_ascii_lowercase();
        if trimmed.len() < 2 || trimmed.len() > 3 {
            return Err(DjPlannerError::UnrecognizedKeyName(raw.to_string()));
        }
        let (num_part, mode_part) = trimmed.split_at(trimmed.len() - 1);
        let open_num: u8 = num_part
            .parse()
            .map_err(|_| DjPlannerError::UnrecognizedKeyName(raw.to_string()))?;
        if !(1..=12).contains(&open_num) {
            return Err(DjPlannerError::InvalidCamelotKey { number: open_num });
        }
        let mode = match mode_part {
            "m" => CamelotMode::MinorA,
            "d" => CamelotMode::MajorB,
            _ => return Err(DjPlannerError::UnrecognizedKeyName(raw.to_string())),
        };
        let camelot_num = ((open_num + 6) % 12) + 1;
        Ok(Self {
            number: camelot_num,
            mode,
        })
    }

    #[must_use]
    pub fn to_standard_key(self) -> &'static str {
        let idx = (self.number.saturating_sub(1) % 12) as usize;
        match self.mode {
            CamelotMode::MinorA => STANDARD_MINOR_NAMES[idx],
            CamelotMode::MajorB => STANDARD_MAJOR_NAMES[idx],
        }
    }

    pub fn from_standard_key(raw: &str) -> Result<Self, DjPlannerError> {
        let normalized = raw.trim().to_ascii_lowercase().replace("  ", " ");
        let is_minor = normalized.ends_with(" minor")
            || normalized.ends_with("min")
            || (normalized.ends_with('m') && !normalized.ends_with("maj"));
        let root_raw = normalized
            .trim_end_matches(" minor")
            .trim_end_matches(" major")
            .trim_end_matches("min")
            .trim_end_matches("maj")
            .trim_end_matches('m')
            .trim();

        let (number, mode) = if is_minor {
            let n = match root_raw {
                "ab" | "g#" => 1,
                "eb" | "d#" => 2,
                "bb" | "a#" => 3,
                "f" => 4,
                "c" => 5,
                "g" => 6,
                "d" => 7,
                "a" => 8,
                "e" => 9,
                "b" | "cb" => 10,
                "f#" | "gb" => 11,
                "db" | "c#" => 12,
                _ => return Err(DjPlannerError::UnrecognizedKeyName(raw.to_string())),
            };
            (n, CamelotMode::MinorA)
        } else {
            let n = match root_raw {
                "b" | "cb" => 1,
                "f#" | "gb" => 2,
                "db" | "c#" => 3,
                "ab" | "g#" => 4,
                "eb" | "d#" => 5,
                "bb" | "a#" => 6,
                "f" => 7,
                "c" => 8,
                "g" => 9,
                "d" => 10,
                "a" => 11,
                "e" | "fb" => 12,
                _ => return Err(DjPlannerError::UnrecognizedKeyName(raw.to_string())),
            };
            (n, CamelotMode::MajorB)
        };

        Ok(Self { number, mode })
    }

    #[must_use]
    pub fn shift_semitones(self, semitones: i8) -> Self {
        let base = i32::from(self.number.saturating_sub(1));
        let shifted = (base + 7 * i32::from(semitones)).rem_euclid(12) as u8;
        Self {
            number: shifted + 1,
            mode: self.mode,
        }
    }
}

fn score_pair(from: CamelotKey, to: CamelotKey) -> (u8, HarmonicRelation) {
    let f = i32::from(from.number.saturating_sub(1)) % 12;
    let t = i32::from(to.number.saturating_sub(1)) % 12;
    let cw = (t - f).rem_euclid(12);
    let dist = cw.min(12 - cw);
    let same_mode = from.mode == to.mode;

    if same_mode {
        match dist {
            0 => (100, HarmonicRelation::SameKey),
            1 => (95, HarmonicRelation::AdjacentFifth),
            2 | 5 => (80, HarmonicRelation::EnergyBoost),
            3 => (55, HarmonicRelation::Clash),
            4 => (45, HarmonicRelation::Clash),
            _ => (35, HarmonicRelation::Clash),
        }
    } else {
        match dist {
            0 => (90, HarmonicRelation::RelativeMajorMinor),
            1 => (70, HarmonicRelation::Diagonal),
            2 => (58, HarmonicRelation::Clash),
            3 => (48, HarmonicRelation::Clash),
            4 => (40, HarmonicRelation::Clash),
            5 => (38, HarmonicRelation::Clash),
            _ => (25, HarmonicRelation::Clash),
        }
    }
}

#[must_use]
pub fn evaluate_harmonic_compatibility(from: CamelotKey, to: CamelotKey) -> HarmonicMatchReport {
    let (base_score, relation_code) = score_pair(from, to);

    let mut best_shift: i8 = 0;
    let mut best_score: u8 = base_score;
    for candidate in [1_i8, -1, 2, -2] {
        let shifted_to = to.shift_semitones(candidate);
        let (candidate_score, _) = score_pair(from, shifted_to);
        if candidate_score > best_score {
            best_score = candidate_score;
            best_shift = candidate;
        }
    }

    HarmonicMatchReport {
        score_0_to_100: base_score,
        relation_code,
        recommended_key_shift_semitones: best_shift,
        shifted_score_0_to_100: best_score,
    }
}
