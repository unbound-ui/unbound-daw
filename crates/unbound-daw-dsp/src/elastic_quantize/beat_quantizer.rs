use serde::{Deserialize, Serialize};
use unbound_daw_core::timebase::PPQ;

use crate::stretch::{StretchError, WarpMap, WarpMarker};
use crate::tempo::TempoIntegrator;

use super::multiband_transient::MultibandTransient;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioQuantizeGrid {
    Quarter,
    Eighth,
    #[default]
    Sixteenth,
    ThirtySecond,
    EighthTriplet,
    SixteenthTriplet,
}

impl AudioQuantizeGrid {
    #[must_use]
    pub const fn beats_per_step(self) -> f64 {
        match self {
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::ThirtySecond => 0.125,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::SixteenthTriplet => 1.0 / 6.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AudioQuantizeConfig {
    pub grid: AudioQuantizeGrid,
    pub strength: f64,
    pub swing: f64,
    pub exclude_window_ms: f64,
    pub max_stretch_ratio: f64,
    pub min_stretch_ratio: f64,
}

impl Default for AudioQuantizeConfig {
    fn default() -> Self {
        Self {
            grid: AudioQuantizeGrid::Sixteenth,
            strength: 1.0,
            swing: 0.5,
            exclude_window_ms: 0.0,
            max_stretch_ratio: 2.0,
            min_stretch_ratio: 0.5,
        }
    }
}

impl AudioQuantizeConfig {
    pub fn validate(&self) -> Result<(), StretchError> {
        if !self.strength.is_finite() || !(0.0..=1.0).contains(&self.strength) {
            return Err(StretchError::InvalidParameter {
                name: "strength",
                value: self.strength,
            });
        }
        if !self.swing.is_finite() || !(0.0..=1.0).contains(&self.swing) {
            return Err(StretchError::InvalidParameter {
                name: "swing",
                value: self.swing,
            });
        }
        if !self.exclude_window_ms.is_finite() || self.exclude_window_ms < 0.0 {
            return Err(StretchError::InvalidParameter {
                name: "exclude_window_ms",
                value: self.exclude_window_ms,
            });
        }
        if !self.min_stretch_ratio.is_finite()
            || !self.max_stretch_ratio.is_finite()
            || self.min_stretch_ratio < 0.25
            || self.max_stretch_ratio > 4.0
            || self.min_stretch_ratio >= self.max_stretch_ratio
        {
            return Err(StretchError::InvalidRatio {
                ratio: self.max_stretch_ratio,
            });
        }
        Ok(())
    }
}

pub struct AudioBeatQuantizer;

impl AudioBeatQuantizer {
    pub fn quantize(
        source_len: usize,
        sample_rate_hz: u32,
        clip_start_tick: u64,
        transients: &[MultibandTransient],
        tempo: &TempoIntegrator,
        cfg: &AudioQuantizeConfig,
    ) -> Result<WarpMap, StretchError> {
        quantize_transients_with_tempo_map(
            source_len,
            sample_rate_hz,
            clip_start_tick,
            transients,
            tempo,
            cfg,
        )
    }
}

pub fn quantize_transients_with_tempo_map(
    source_len: usize,
    sample_rate_hz: u32,
    clip_start_tick: u64,
    transients: &[MultibandTransient],
    tempo: &TempoIntegrator,
    cfg: &AudioQuantizeConfig,
) -> Result<WarpMap, StretchError> {
    if source_len == 0 {
        return Err(StretchError::EmptySource);
    }
    if !(8_000..=192_000).contains(&sample_rate_hz) {
        return Err(StretchError::InvalidSampleRate { sample_rate_hz });
    }
    cfg.validate()?;

    let sr = f64::from(sample_rate_hz);
    let clip_start_beat = (clip_start_tick as f64) / (PPQ as f64);
    let clip_start_sample = tempo.beat_to_sample(clip_start_beat);
    let step_beats = cfg.grid.beats_per_step();
    let exclude_frames = (cfg.exclude_window_ms / 1_000.0) * sr;

    let mut sorted_frames: Vec<usize> = transients
        .iter()
        .map(|t| t.sample_frame)
        .filter(|&f| f > 0 && f < source_len)
        .collect();
    sorted_frames.sort_unstable();
    sorted_frames.dedup();

    let mut markers = Vec::with_capacity(sorted_frames.len() + 2);
    markers.push(WarpMarker {
        source_frame: 0.0,
        target_frame: 0.0,
    });

    for src_frame_usize in sorted_frames {
        let src_frame = src_frame_usize as f64;
        let abs_sample = clip_start_sample + src_frame;
        let beat = tempo.sample_to_beat(abs_sample);

        let nearest_step = (beat / step_beats).round().max(0.0);
        let step_idx = nearest_step as u64;
        let mut grid_beat = nearest_step * step_beats;
        if step_idx % 2 == 1 {
            let swing_shift = (cfg.swing - 0.5) * 2.0 * (step_beats * 0.5);
            grid_beat += swing_shift;
        }

        let grid_abs_sample = tempo.beat_to_sample(grid_beat.max(0.0));
        let ideal_target =
            (grid_abs_sample - clip_start_sample).clamp(1.0, (source_len - 1) as f64);
        let diff = ideal_target - src_frame;

        let blended_target = if diff.abs() <= exclude_frames {
            src_frame
        } else {
            src_frame + diff * cfg.strength
        };

        let prev = markers[markers.len() - 1];
        let src_delta = src_frame - prev.source_frame;
        if src_delta < 2.0 {
            continue;
        }
        let min_target = prev.target_frame + (src_delta * cfg.min_stretch_ratio).max(1.0);
        let max_target = prev.target_frame + (src_delta * cfg.max_stretch_ratio);
        let clamped_target = blended_target.clamp(min_target, max_target);

        let remaining_src = (source_len as f64) - src_frame;
        let max_allowed_before_end =
            (source_len as f64) - (remaining_src * cfg.min_stretch_ratio).max(1.0);
        if clamped_target >= max_allowed_before_end {
            continue;
        }

        markers.push(WarpMarker {
            source_frame: src_frame,
            target_frame: clamped_target,
        });
    }

    let last = markers[markers.len() - 1];
    let tail_src = (source_len as f64) - last.source_frame;
    let min_end = last.target_frame + (tail_src * cfg.min_stretch_ratio).max(1.0);
    let max_end = last.target_frame + (tail_src * cfg.max_stretch_ratio);
    let final_target = (source_len as f64).clamp(min_end, max_end);

    markers.push(WarpMarker {
        source_frame: source_len as f64,
        target_frame: final_target,
    });

    WarpMap::from_markers(source_len, markers)
}
