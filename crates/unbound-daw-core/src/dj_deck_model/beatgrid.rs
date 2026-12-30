use serde::{Deserialize, Serialize};

use super::{
    DEFAULT_DJ_BPM_MILLI, DEFAULT_SAMPLE_RATE_HZ, DjDeckModelError, MAX_SAMPLE_RATE_HZ,
    MIN_SAMPLE_RATE_HZ, validate_bpm_milli,
};

pub const MIN_BEATS_PER_BAR: u8 = 1;
pub const MAX_BEATS_PER_BAR: u8 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeatgridAnchor {
    pub sample_frame: u64,
    pub bpm_milli: u32,
    pub beats_per_bar: u8,
    pub beat_index_in_bar: u8,
}

impl BeatgridAnchor {
    pub const fn new(
        sample_frame: u64,
        bpm_milli: u32,
        beats_per_bar: u8,
        beat_index_in_bar: u8,
    ) -> Self {
        Self {
            sample_frame,
            bpm_milli,
            beats_per_bar,
            beat_index_in_bar,
        }
    }

    pub fn validate(&self) -> Result<(), DjDeckModelError> {
        validate_bpm_milli(self.bpm_milli)?;
        if !(MIN_BEATS_PER_BAR..=MAX_BEATS_PER_BAR).contains(&self.beats_per_bar) {
            return Err(DjDeckModelError::InvalidBeatgridAnchor {
                reason: format!(
                    "beats_per_bar {} out of range [{MIN_BEATS_PER_BAR}, {MAX_BEATS_PER_BAR}]",
                    self.beats_per_bar
                ),
            });
        }
        if self.beat_index_in_bar >= self.beats_per_bar {
            return Err(DjDeckModelError::InvalidBeatgridAnchor {
                reason: format!(
                    "beat_index_in_bar {} must be < beats_per_bar {}",
                    self.beat_index_in_bar, self.beats_per_bar
                ),
            });
        }
        Ok(())
    }

    pub fn samples_per_beat(&self, sample_rate_hz: u32) -> f64 {
        f64::from(sample_rate_hz) * 60_000.0 / f64::from(self.bpm_milli)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beatgrid {
    pub sample_rate_hz: u32,
    pub downbeat_offset_samples: i64,
    pub anchors: Vec<BeatgridAnchor>,
}

impl Default for Beatgrid {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            downbeat_offset_samples: 0,
            anchors: vec![BeatgridAnchor::new(0, DEFAULT_DJ_BPM_MILLI, 4, 0)],
        }
    }
}

impl Beatgrid {
    pub fn new(
        sample_rate_hz: u32,
        downbeat_offset_samples: i64,
        anchors: Vec<BeatgridAnchor>,
    ) -> Result<Self, DjDeckModelError> {
        let grid = Self {
            sample_rate_hz,
            downbeat_offset_samples,
            anchors,
        };
        grid.validate()?;
        Ok(grid)
    }

    pub fn validate(&self) -> Result<(), DjDeckModelError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(DjDeckModelError::SampleRateOutOfRange {
                sample_rate_hz: self.sample_rate_hz,
                min: MIN_SAMPLE_RATE_HZ,
                max: MAX_SAMPLE_RATE_HZ,
            });
        }
        if self.anchors.is_empty() {
            return Err(DjDeckModelError::InvalidBeatgridAnchor {
                reason: "beatgrid must contain at least one anchor".to_owned(),
            });
        }
        let mut prev_sample: Option<u64> = None;
        for anchor in &self.anchors {
            anchor.validate()?;
            if let Some(prev) = prev_sample
                && anchor.sample_frame <= prev
            {
                return Err(DjDeckModelError::NonMonotonicBeatgridAnchor {
                    previous_sample: prev,
                    current_sample: anchor.sample_frame,
                });
            }
            prev_sample = Some(anchor.sample_frame);
        }
        Ok(())
    }

    fn effective_anchor_sample(&self, anchor: &BeatgridAnchor) -> f64 {
        (anchor.sample_frame as f64) + (self.downbeat_offset_samples as f64)
    }

    pub fn sample_to_beat(&self, sample_frame: u64) -> Result<f64, DjDeckModelError> {
        self.validate()?;
        let target = sample_frame as f64;
        let first = match self.anchors.first() {
            Some(anchor) => anchor,
            None => {
                return Err(DjDeckModelError::InvalidBeatgridAnchor {
                    reason: "beatgrid must contain at least one anchor".to_owned(),
                });
            }
        };
        let first_pos = self.effective_anchor_sample(first);
        if target < first_pos {
            return Ok((target - first_pos) / first.samples_per_beat(self.sample_rate_hz));
        }

        let mut accumulated_beats = 0.0_f64;
        for idx in 0..self.anchors.len() {
            let current = self.anchors[idx];
            let current_pos = self.effective_anchor_sample(&current);
            let spb = current.samples_per_beat(self.sample_rate_hz);
            if let Some(next) = self.anchors.get(idx + 1) {
                let next_pos = self.effective_anchor_sample(next);
                if target < next_pos {
                    return Ok(accumulated_beats + (target - current_pos) / spb);
                }
                accumulated_beats += (next_pos - current_pos) / spb;
            } else {
                return Ok(accumulated_beats + (target - current_pos) / spb);
            }
        }
        Ok(accumulated_beats)
    }

    pub fn beat_to_sample(&self, beat_position: f64) -> Result<u64, DjDeckModelError> {
        self.validate()?;
        if !beat_position.is_finite() {
            return Err(DjDeckModelError::NonFiniteFloat {
                field: "beat_position".to_owned(),
            });
        }
        let first = match self.anchors.first() {
            Some(anchor) => anchor,
            None => {
                return Err(DjDeckModelError::InvalidBeatgridAnchor {
                    reason: "beatgrid must contain at least one anchor".to_owned(),
                });
            }
        };
        let first_pos = self.effective_anchor_sample(first);
        if beat_position < 0.0 {
            let sample = first_pos + beat_position * first.samples_per_beat(self.sample_rate_hz);
            return Ok(sample.max(0.0).round() as u64);
        }

        let mut accumulated_beats = 0.0_f64;
        for idx in 0..self.anchors.len() {
            let current = self.anchors[idx];
            let current_pos = self.effective_anchor_sample(&current);
            let spb = current.samples_per_beat(self.sample_rate_hz);
            if let Some(next) = self.anchors.get(idx + 1) {
                let next_pos = self.effective_anchor_sample(next);
                let segment_beats = (next_pos - current_pos) / spb;
                if beat_position < accumulated_beats + segment_beats {
                    let sample = current_pos + (beat_position - accumulated_beats) * spb;
                    return Ok(sample.max(0.0).round() as u64);
                }
                accumulated_beats += segment_beats;
            } else {
                let sample = current_pos + (beat_position - accumulated_beats) * spb;
                return Ok(sample.max(0.0).round() as u64);
            }
        }
        Ok(0)
    }

    pub fn anchor_at_sample(&self, sample_frame: u64) -> Result<BeatgridAnchor, DjDeckModelError> {
        self.validate()?;
        let target = sample_frame as f64;
        let mut active = match self.anchors.first() {
            Some(anchor) => *anchor,
            None => {
                return Err(DjDeckModelError::InvalidBeatgridAnchor {
                    reason: "beatgrid must contain at least one anchor".to_owned(),
                });
            }
        };
        for anchor in &self.anchors {
            if self.effective_anchor_sample(anchor) <= target {
                active = *anchor;
            } else {
                break;
            }
        }
        Ok(active)
    }

    pub fn bpm_milli_at_sample(&self, sample_frame: u64) -> Result<u32, DjDeckModelError> {
        Ok(self.anchor_at_sample(sample_frame)?.bpm_milli)
    }

    pub fn quantize_sample(
        &self,
        sample_frame: u64,
        subdivision_beats: f64,
    ) -> Result<u64, DjDeckModelError> {
        if !subdivision_beats.is_finite() || subdivision_beats <= 0.0 {
            return Err(DjDeckModelError::FloatOutOfRange {
                field: "subdivision_beats".to_owned(),
                value: subdivision_beats,
                min: f64::MIN_POSITIVE,
                max: 64.0,
            });
        }
        let beat = self.sample_to_beat(sample_frame)?;
        let snapped_beat = (beat / subdivision_beats).round() * subdivision_beats;
        self.beat_to_sample(snapped_beat)
    }
}
