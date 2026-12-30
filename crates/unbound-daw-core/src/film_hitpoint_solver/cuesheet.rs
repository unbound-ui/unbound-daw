use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::error::FilmSolverError;
use super::hitpoint::MeterSignature;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CueUsageKind {
    BackgroundInstrumental,
    BackgroundVocal,
    VisualInstrumental,
    VisualVocal,
    MainTitle,
    EndTitle,
    Logo,
}

impl CueUsageKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::BackgroundInstrumental => "BI",
            Self::BackgroundVocal => "BV",
            Self::VisualInstrumental => "VI",
            Self::VisualVocal => "VV",
            Self::MainTitle => "MT",
            Self::EndTitle => "ET",
            Self::Logo => "LG",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RightsShare {
    pub name: String,
    pub role: String,
    pub pro_affiliation: String,
    pub share_percent: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CueTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
}

impl CueTimecode {
    pub fn from_frame_index(frame_index: u64, frame_rate: f64, drop_frame: bool) -> Self {
        let nominal_fps = frame_rate.round().max(1.0) as u64;
        if drop_frame && nominal_fps == 30 {
            let ten_min_frames = 17_982u64;
            let one_min_frames = 1_798u64;
            let d = frame_index / ten_min_frames;
            let m = frame_index % ten_min_frames;
            let dropped = if m >= 2 {
                18 * d + 2 * ((m - 2) / one_min_frames)
            } else {
                18 * d
            };
            let adjusted = frame_index.saturating_add(dropped);
            let frames = (adjusted % 30) as u8;
            let total_seconds = adjusted / 30;
            let seconds = (total_seconds % 60) as u8;
            let total_minutes = total_seconds / 60;
            let minutes = (total_minutes % 60) as u8;
            let hours = ((total_minutes / 60) % 24) as u8;
            return Self {
                hours,
                minutes,
                seconds,
                frames,
                drop_frame: true,
            };
        }

        let frames = (frame_index % nominal_fps) as u8;
        let total_seconds = frame_index / nominal_fps;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = ((total_minutes / 60) % 24) as u8;
        Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame,
        }
    }

    pub fn to_frame_index(self, frame_rate: f64) -> u64 {
        let nominal_fps = frame_rate.round().max(1.0) as u64;
        let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let raw_frames =
            ((total_minutes * 60 + u64::from(self.seconds)) * nominal_fps) + u64::from(self.frames);
        if self.drop_frame && nominal_fps == 30 {
            let dropped = 2 * (total_minutes - total_minutes / 10);
            raw_frames.saturating_sub(dropped)
        } else {
            raw_frames
        }
    }

    pub fn format_smpte(self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CueSheetEntry {
    pub cue_number: String,
    pub title: String,
    pub start_frame: u64,
    pub end_frame: u64,
    pub bpm: f64,
    pub meter: MeterSignature,
    pub usage: CueUsageKind,
    pub composer: String,
    pub publisher: String,
    pub rights_owner: String,
    pub rights_shares: Vec<RightsShare>,
    pub reel_name: String,
    pub notes: String,
}

impl CueSheetEntry {
    pub const fn duration_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn duration_seconds(&self, frame_rate: f64) -> f64 {
        if !frame_rate.is_finite() || frame_rate <= 0.0 {
            return 0.0;
        }
        (self.duration_frames() as f64) / frame_rate
    }

    pub fn start_timecode(&self, frame_rate: f64, drop_frame: bool) -> CueTimecode {
        CueTimecode::from_frame_index(self.start_frame, frame_rate, drop_frame)
    }

    pub fn end_timecode(&self, frame_rate: f64, drop_frame: bool) -> CueTimecode {
        CueTimecode::from_frame_index(self.end_frame, frame_rate, drop_frame)
    }

    pub fn duration_timecode(&self, frame_rate: f64, drop_frame: bool) -> CueTimecode {
        CueTimecode::from_frame_index(self.duration_frames(), frame_rate, drop_frame)
    }

    pub fn validate(&self) -> Result<(), FilmSolverError> {
        if self.cue_number.trim().is_empty() {
            return Err(FilmSolverError::InvalidCueNumber(self.cue_number.clone()));
        }
        if self.title.trim().is_empty() {
            return Err(FilmSolverError::EmptyCueTitle {
                cue_number: self.cue_number.clone(),
            });
        }
        if self.start_frame >= self.end_frame {
            return Err(FilmSolverError::InvalidCueTimeRange {
                cue_number: self.cue_number.clone(),
                start_frame: self.start_frame,
                end_frame: self.end_frame,
            });
        }
        if !self.bpm.is_finite() || self.bpm <= 0.0 {
            return Err(FilmSolverError::InvalidCueBpm {
                cue_number: self.cue_number.clone(),
                bpm: self.bpm,
            });
        }
        self.meter.validate()?;
        if !self.rights_shares.is_empty() {
            let mut total: u16 = 0;
            for share in &self.rights_shares {
                if share.name.trim().is_empty() || share.share_percent == 0 {
                    return Err(FilmSolverError::InvalidRightsShareEntry {
                        cue_number: self.cue_number.clone(),
                    });
                }
                total = total.saturating_add(share.share_percent);
            }
            if total != 100 {
                return Err(FilmSolverError::InvalidRightsShareTotal {
                    cue_number: self.cue_number.clone(),
                    total_percent: total,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CueSheetDocument {
    pub production_title: String,
    pub episode_or_reel: String,
    pub frame_rate: f64,
    pub drop_frame: bool,
    pub entries: Vec<CueSheetEntry>,
    pub metadata: BTreeMap<String, String>,
}

impl CueSheetDocument {
    pub fn validate(&self) -> Result<(), FilmSolverError> {
        if self.production_title.trim().is_empty() {
            return Err(FilmSolverError::EmptyProductionTitle);
        }
        if !self.frame_rate.is_finite() || self.frame_rate <= 0.0 {
            return Err(FilmSolverError::InvalidFrameRate(self.frame_rate));
        }
        let mut seen_numbers = BTreeSet::new();
        for entry in &self.entries {
            entry.validate()?;
            if !seen_numbers.insert(entry.cue_number.clone()) {
                return Err(FilmSolverError::DuplicateCueNumber(
                    entry.cue_number.clone(),
                ));
            }
        }
        Ok(())
    }

    pub fn sorted_entries(&self) -> Vec<&CueSheetEntry> {
        let mut refs: Vec<&CueSheetEntry> = self.entries.iter().collect();
        refs.sort_by(|a, b| {
            a.start_frame
                .cmp(&b.start_frame)
                .then_with(|| a.end_frame.cmp(&b.end_frame))
                .then_with(|| a.cue_number.cmp(&b.cue_number))
        });
        refs
    }

    pub fn total_music_frames(&self) -> u64 {
        self.entries.iter().fold(0u64, |acc, entry| {
            acc.saturating_add(entry.duration_frames())
        })
    }

    pub fn total_music_seconds(&self) -> f64 {
        if !self.frame_rate.is_finite() || self.frame_rate <= 0.0 {
            return 0.0;
        }
        (self.total_music_frames() as f64) / self.frame_rate
    }
}
