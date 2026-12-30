use serde::{Deserialize, Serialize};

use crate::id::{AudioAssetId, TrackId};

use super::{
    Beatgrid, CrossfaderAssign, DeckChannelMixerState, DeckCueLoopBank, DeckSlot, DjDeckModelError,
    MAX_KEY_SHIFT_SEMITONES, MIN_KEY_SHIFT_SEMITONES, TempoRangeMode, validate_finite_f32_range,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DeckTransportState {
    Stopped,
    Playing,
    Paused,
    CuePreview,
    VinylBrake,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PlatterMode {
    Vinyl,
    Cdj,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum QuantizeGrid {
    Off,
    Beat1Over4,
    Beat1Over2,
    Beat1,
    Bar1,
}

impl QuantizeGrid {
    pub fn subdivision_beats(self, beats_per_bar: u8) -> Option<f64> {
        match self {
            Self::Off => None,
            Self::Beat1Over4 => Some(0.25),
            Self::Beat1Over2 => Some(0.5),
            Self::Beat1 => Some(1.0),
            Self::Bar1 => Some(f64::from(beats_per_bar.max(1))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SlipState {
    pub enabled: bool,
    pub background_sample: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DjDeckState {
    pub slot: DeckSlot,
    pub loaded_asset_id: Option<AudioAssetId>,
    pub source_track_id: Option<TrackId>,
    pub transport: DeckTransportState,
    pub playhead_sample: u64,
    pub cue_sample: u64,
    pub pitch_fader_normalized: f32,
    pub tempo_range: TempoRangeMode,
    pub key_lock_enabled: bool,
    pub key_shift_semitones: i8,
    pub slip: SlipState,
    pub quantize_enabled: bool,
    pub quantize_grid: QuantizeGrid,
    pub platter_mode: PlatterMode,
    pub crossfader_assign: CrossfaderAssign,
    pub sync_enabled: bool,
    pub beatgrid: Beatgrid,
    pub cues_loops: DeckCueLoopBank,
    pub mixer: DeckChannelMixerState,
}

impl DjDeckState {
    pub fn default_for_slot(slot: DeckSlot) -> Self {
        Self {
            slot,
            loaded_asset_id: None,
            source_track_id: None,
            transport: DeckTransportState::Stopped,
            playhead_sample: 0,
            cue_sample: 0,
            pitch_fader_normalized: 0.0,
            tempo_range: TempoRangeMode::Pct8,
            key_lock_enabled: true,
            key_shift_semitones: 0,
            slip: SlipState::default(),
            quantize_enabled: true,
            quantize_grid: QuantizeGrid::Beat1,
            platter_mode: PlatterMode::Vinyl,
            crossfader_assign: slot.default_crossfader_assign(),
            sync_enabled: false,
            beatgrid: Beatgrid::default(),
            cues_loops: DeckCueLoopBank::default(),
            mixer: DeckChannelMixerState::default(),
        }
    }

    pub fn effective_playback_rate(&self) -> f32 {
        (1.0 + self.pitch_fader_normalized * self.tempo_range.max_ratio_offset()).max(0.0)
    }

    pub fn effective_bpm_milli(&self) -> Result<u32, DjDeckModelError> {
        let base_bpm = self.beatgrid.bpm_milli_at_sample(self.playhead_sample)?;
        let scaled = (f64::from(base_bpm) * f64::from(self.effective_playback_rate())).round();
        Ok(scaled.max(0.0) as u32)
    }

    pub fn snap_sample_if_quantized(&self, target_sample: u64) -> Result<u64, DjDeckModelError> {
        if !self.quantize_enabled {
            return Ok(target_sample);
        }
        let anchor = self.beatgrid.anchor_at_sample(target_sample)?;
        match self.quantize_grid.subdivision_beats(anchor.beats_per_bar) {
            Some(subdivision) => self.beatgrid.quantize_sample(target_sample, subdivision),
            None => Ok(target_sample),
        }
    }

    pub fn advance_slip_background(&mut self, delta_samples: u64) {
        if self.slip.enabled {
            self.slip.background_sample = self.slip.background_sample.saturating_add(delta_samples);
        } else {
            self.slip.background_sample = self.playhead_sample;
        }
    }

    pub fn release_slip_to_playhead(&mut self) {
        if self.slip.enabled {
            self.playhead_sample = self.slip.background_sample;
        }
    }

    pub fn validate(&self) -> Result<(), DjDeckModelError> {
        validate_finite_f32_range(
            "deck.pitch_fader_normalized",
            self.pitch_fader_normalized,
            -1.0,
            1.0,
        )?;
        if !(MIN_KEY_SHIFT_SEMITONES..=MAX_KEY_SHIFT_SEMITONES).contains(&self.key_shift_semitones)
        {
            return Err(DjDeckModelError::KeyShiftOutOfRange {
                semitones: self.key_shift_semitones,
                min: MIN_KEY_SHIFT_SEMITONES,
                max: MAX_KEY_SHIFT_SEMITONES,
            });
        }
        self.beatgrid.validate()?;
        self.cues_loops.validate()?;
        self.mixer.validate(self.slot)?;
        Ok(())
    }
}
