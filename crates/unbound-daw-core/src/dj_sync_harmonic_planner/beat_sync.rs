use serde::{Deserialize, Serialize};

use crate::dj_sync_harmonic_planner::DjPlannerError;

pub const DEFAULT_PHASE_GAIN_KP: f64 = 0.25;
pub const DEFAULT_MAX_NUDGE_RATIO: f64 = 0.06;
pub const DEFAULT_PHASE_CONVERGENCE_TOLERANCE: f64 = 0.002;
const OCTAVE_FOLD_CANDIDATES: [f64; 3] = [1.0, 2.0, 0.5];
const SECONDS_PER_MINUTE: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SyncMode {
    Off,
    TempoSync,
    BeatSync,
    PhaseLock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum QuantizeGrid {
    Off,
    Beat1,
    BeatHalf,
    BeatQuarter,
    Bar1,
}

impl QuantizeGrid {
    #[must_use]
    pub fn beats(self, beats_per_bar: u8) -> Option<f64> {
        match self {
            Self::Off => None,
            Self::Beat1 => Some(1.0),
            Self::BeatHalf => Some(0.5),
            Self::BeatQuarter => Some(0.25),
            Self::Bar1 => Some(f64::from(beats_per_bar.max(1))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeatgridAnchor {
    pub sample_frame: u64,
    pub bpm_milli: u32,
    pub beats_per_bar: u8,
    pub beat_index_in_bar: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MasterClockCandidate {
    pub deck_id: String,
    pub is_playing: bool,
    pub is_explicit_master: bool,
    pub priority: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DeckSyncRequest {
    pub mode: SyncMode,
    pub master_bpm: f64,
    pub deck_bpm: f64,
    pub master_phase_beats: f64,
    pub deck_phase_beats: f64,
    pub sample_rate: u32,
    pub current_sample: u64,
    pub quantize_grid: QuantizeGrid,
    pub beats_per_bar: u8,
    pub kp: f64,
    pub ki: f64,
    pub integral_error_beats: f64,
    pub max_nudge_ratio: f64,
}

impl DeckSyncRequest {
    #[must_use]
    pub fn new(
        mode: SyncMode,
        master_bpm: f64,
        deck_bpm: f64,
        master_phase_beats: f64,
        deck_phase_beats: f64,
        sample_rate: u32,
        current_sample: u64,
    ) -> Self {
        Self {
            mode,
            master_bpm,
            deck_bpm,
            master_phase_beats,
            deck_phase_beats,
            sample_rate,
            current_sample,
            quantize_grid: QuantizeGrid::Beat1,
            beats_per_bar: 4,
            kp: DEFAULT_PHASE_GAIN_KP,
            ki: 0.0,
            integral_error_beats: 0.0,
            max_nudge_ratio: DEFAULT_MAX_NUDGE_RATIO,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DeckSyncSolution {
    pub playback_rate_ratio: f64,
    pub octave_fold_factor: f64,
    pub phase_error_beats: f64,
    pub nudge_rate_delta: f64,
    pub quantized_launch_sample: u64,
}

fn validate_positive_finite(value: f64, field: &'static str) -> Result<(), DjPlannerError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(DjPlannerError::InvalidBpm {
            field,
            value: value.to_string(),
        });
    }
    Ok(())
}

#[must_use]
pub fn wrap_phase_error(delta_beats: f64) -> f64 {
    let mut wrapped = (delta_beats + 0.5).rem_euclid(1.0) - 0.5;
    if wrapped >= 0.5 {
        wrapped -= 1.0;
    }
    if wrapped == 0.0 { 0.0 } else { wrapped }
}

pub fn compute_best_octave_fold(master_bpm: f64, deck_bpm: f64) -> Result<f64, DjPlannerError> {
    validate_positive_finite(master_bpm, "master_bpm")?;
    validate_positive_finite(deck_bpm, "deck_bpm")?;

    let mut best_factor = OCTAVE_FOLD_CANDIDATES[0];
    let mut best_diff = (best_factor * deck_bpm - master_bpm).abs();

    for &candidate in &OCTAVE_FOLD_CANDIDATES[1..] {
        let diff = (candidate * deck_bpm - master_bpm).abs();
        if diff < best_diff {
            best_diff = diff;
            best_factor = candidate;
        }
    }

    Ok(best_factor)
}

fn compute_quantized_launch_sample(
    current_sample: u64,
    master_phase_beats: f64,
    master_bpm: f64,
    sample_rate: u32,
    quantize_grid: QuantizeGrid,
    beats_per_bar: u8,
) -> u64 {
    let Some(grid_beats) = quantize_grid.beats(beats_per_bar) else {
        return current_sample;
    };
    let phase_in_grid = master_phase_beats.rem_euclid(grid_beats);
    let beats_until_next = if phase_in_grid == 0.0 {
        0.0
    } else {
        grid_beats - phase_in_grid
    };
    let samples_per_beat = f64::from(sample_rate) * SECONDS_PER_MINUTE / master_bpm;
    let delta_samples = (beats_until_next * samples_per_beat).round();
    if delta_samples <= 0.0 || !delta_samples.is_finite() {
        return current_sample;
    }
    current_sample.saturating_add(delta_samples as u64)
}

pub fn solve_deck_sync(request: &DeckSyncRequest) -> Result<DeckSyncSolution, DjPlannerError> {
    if request.sample_rate == 0 {
        return Err(DjPlannerError::InvalidSampleRate(request.sample_rate));
    }
    validate_positive_finite(request.master_bpm, "master_bpm")?;
    validate_positive_finite(request.deck_bpm, "deck_bpm")?;
    if !request.master_phase_beats.is_finite() {
        return Err(DjPlannerError::InvalidPhase {
            field: "master_phase_beats",
        });
    }
    if !request.deck_phase_beats.is_finite() {
        return Err(DjPlannerError::InvalidPhase {
            field: "deck_phase_beats",
        });
    }
    if !request.kp.is_finite() || request.kp < 0.0 {
        return Err(DjPlannerError::InvalidParameter {
            field: "kp",
            reason: "must be finite and non-negative",
        });
    }
    if !request.ki.is_finite() || request.ki < 0.0 {
        return Err(DjPlannerError::InvalidParameter {
            field: "ki",
            reason: "must be finite and non-negative",
        });
    }
    if !request.integral_error_beats.is_finite() {
        return Err(DjPlannerError::InvalidPhase {
            field: "integral_error_beats",
        });
    }
    if !request.max_nudge_ratio.is_finite()
        || request.max_nudge_ratio < 0.0
        || request.max_nudge_ratio > 0.5
    {
        return Err(DjPlannerError::InvalidParameter {
            field: "max_nudge_ratio",
            reason: "must be finite and within [0.0, 0.5]",
        });
    }
    if request.beats_per_bar == 0 {
        return Err(DjPlannerError::InvalidParameter {
            field: "beats_per_bar",
            reason: "must be at least 1",
        });
    }

    let phase_error_beats = wrap_phase_error(request.master_phase_beats - request.deck_phase_beats);

    if request.mode == SyncMode::Off {
        return Ok(DeckSyncSolution {
            playback_rate_ratio: 1.0,
            octave_fold_factor: 1.0,
            phase_error_beats,
            nudge_rate_delta: 0.0,
            quantized_launch_sample: request.current_sample,
        });
    }

    let octave_fold_factor = compute_best_octave_fold(request.master_bpm, request.deck_bpm)?;
    let base_rate = request.master_bpm / (octave_fold_factor * request.deck_bpm);

    let nudge_rate_delta = match request.mode {
        SyncMode::Off | SyncMode::TempoSync => 0.0,
        SyncMode::BeatSync | SyncMode::PhaseLock => {
            let raw = request.kp * phase_error_beats + request.ki * request.integral_error_beats;
            raw.clamp(-request.max_nudge_ratio, request.max_nudge_ratio)
        }
    };

    let playback_rate_ratio = base_rate * (1.0 + nudge_rate_delta);
    let quantized_launch_sample = compute_quantized_launch_sample(
        request.current_sample,
        request.master_phase_beats,
        request.master_bpm,
        request.sample_rate,
        request.quantize_grid,
        request.beats_per_bar,
    );

    Ok(DeckSyncSolution {
        playback_rate_ratio,
        octave_fold_factor,
        phase_error_beats,
        nudge_rate_delta,
        quantized_launch_sample,
    })
}

pub fn compute_slip_return_sample(
    slip_origin_sample: u64,
    elapsed_master_beats: f64,
    deck_bpm: f64,
    sample_rate: u32,
    octave_fold_factor: f64,
) -> Result<u64, DjPlannerError> {
    if sample_rate == 0 {
        return Err(DjPlannerError::InvalidSampleRate(sample_rate));
    }
    validate_positive_finite(deck_bpm, "deck_bpm")?;
    validate_positive_finite(octave_fold_factor, "octave_fold_factor")?;
    if !elapsed_master_beats.is_finite() || elapsed_master_beats < 0.0 {
        return Err(DjPlannerError::InvalidPhase {
            field: "elapsed_master_beats",
        });
    }
    let effective_bpm = deck_bpm * octave_fold_factor;
    let delta_samples = (elapsed_master_beats * f64::from(sample_rate) * SECONDS_PER_MINUTE
        / effective_bpm)
        .round();
    Ok(slip_origin_sample.saturating_add(delta_samples as u64))
}

#[must_use]
pub fn arbitrate_master_deck(candidates: &[MasterClockCandidate]) -> Option<String> {
    if let Some(explicit) = candidates
        .iter()
        .find(|c| c.is_playing && c.is_explicit_master)
    {
        return Some(explicit.deck_id.clone());
    }
    if let Some(playing) = candidates
        .iter()
        .filter(|c| c.is_playing)
        .max_by_key(|c| c.priority)
    {
        return Some(playing.deck_id.clone());
    }
    candidates.first().map(|c| c.deck_id.clone())
}

fn validate_beatgrid(anchors: &[BeatgridAnchor], sample_rate: u32) -> Result<(), DjPlannerError> {
    if sample_rate == 0 {
        return Err(DjPlannerError::InvalidSampleRate(sample_rate));
    }
    if anchors.is_empty() {
        return Err(DjPlannerError::InvalidBeatgrid("anchors must not be empty"));
    }
    let mut prev_sample: Option<u64> = None;
    for anchor in anchors {
        if anchor.bpm_milli == 0 {
            return Err(DjPlannerError::InvalidBeatgrid(
                "anchor bpm_milli must be greater than zero",
            ));
        }
        if anchor.beats_per_bar == 0 {
            return Err(DjPlannerError::InvalidBeatgrid(
                "anchor beats_per_bar must be greater than zero",
            ));
        }
        if let Some(prev) = prev_sample
            && anchor.sample_frame <= prev
        {
            return Err(DjPlannerError::InvalidBeatgrid(
                "anchors must have strictly increasing sample_frame",
            ));
        }
        prev_sample = Some(anchor.sample_frame);
    }
    Ok(())
}

pub fn sample_to_continuous_beat(
    anchors: &[BeatgridAnchor],
    sample_frame: u64,
    sample_rate: u32,
) -> Result<f64, DjPlannerError> {
    validate_beatgrid(anchors, sample_rate)?;
    let sr = f64::from(sample_rate);
    let mut beat_acc = 0.0_f64;

    if sample_frame < anchors[0].sample_frame {
        let bpm = f64::from(anchors[0].bpm_milli) / 1000.0;
        let delta_samples = (anchors[0].sample_frame - sample_frame) as f64;
        return Ok(-(delta_samples * bpm / (sr * SECONDS_PER_MINUTE)));
    }

    for i in 0..anchors.len() {
        let start = anchors[i].sample_frame;
        let bpm = f64::from(anchors[i].bpm_milli) / 1000.0;
        let beats_per_sample = bpm / (sr * SECONDS_PER_MINUTE);
        let seg_end = if i + 1 < anchors.len() {
            anchors[i + 1].sample_frame
        } else {
            sample_frame.max(start)
        };
        if sample_frame <= seg_end {
            beat_acc += (sample_frame - start) as f64 * beats_per_sample;
            return Ok(beat_acc);
        }
        beat_acc += (seg_end - start) as f64 * beats_per_sample;
    }

    Ok(beat_acc)
}

pub fn continuous_beat_to_sample(
    anchors: &[BeatgridAnchor],
    target_beat: f64,
    sample_rate: u32,
) -> Result<u64, DjPlannerError> {
    validate_beatgrid(anchors, sample_rate)?;
    if !target_beat.is_finite() || target_beat < 0.0 {
        return Err(DjPlannerError::InvalidPhase {
            field: "target_beat",
        });
    }
    let sr = f64::from(sample_rate);
    let mut beat_acc = 0.0_f64;

    for i in 0..anchors.len() {
        let start = anchors[i].sample_frame;
        let bpm = f64::from(anchors[i].bpm_milli) / 1000.0;
        let samples_per_beat = (sr * SECONDS_PER_MINUTE) / bpm;
        let beats_per_sample = 1.0 / samples_per_beat;
        if i + 1 < anchors.len() {
            let next_start = anchors[i + 1].sample_frame;
            let seg_beats = (next_start - start) as f64 * beats_per_sample;
            if target_beat <= beat_acc + seg_beats {
                let offset = ((target_beat - beat_acc) * samples_per_beat).round() as u64;
                return Ok(start.saturating_add(offset));
            }
            beat_acc += seg_beats;
        } else {
            let offset = ((target_beat - beat_acc) * samples_per_beat).round() as u64;
            return Ok(start.saturating_add(offset));
        }
    }

    Ok(anchors[0].sample_frame)
}

pub fn simulate_phase_lock_convergence(
    initial_phase_error: f64,
    kp: f64,
    ki: f64,
    max_nudge_ratio: f64,
    steps_per_beat: usize,
    max_beats: f64,
) -> Result<(f64, bool), DjPlannerError> {
    if !initial_phase_error.is_finite() {
        return Err(DjPlannerError::InvalidPhase {
            field: "initial_phase_error",
        });
    }
    if !kp.is_finite() || kp < 0.0 {
        return Err(DjPlannerError::InvalidParameter {
            field: "kp",
            reason: "must be finite and non-negative",
        });
    }
    if !ki.is_finite() || ki < 0.0 {
        return Err(DjPlannerError::InvalidParameter {
            field: "ki",
            reason: "must be finite and non-negative",
        });
    }
    if !max_nudge_ratio.is_finite() || max_nudge_ratio <= 0.0 || max_nudge_ratio > 0.5 {
        return Err(DjPlannerError::InvalidParameter {
            field: "max_nudge_ratio",
            reason: "must be finite and within (0.0, 0.5]",
        });
    }
    if steps_per_beat == 0 {
        return Err(DjPlannerError::InvalidParameter {
            field: "steps_per_beat",
            reason: "must be at least 1",
        });
    }
    if !max_beats.is_finite() || max_beats <= 0.0 {
        return Err(DjPlannerError::InvalidParameter {
            field: "max_beats",
            reason: "must be finite and positive",
        });
    }

    let dt = 1.0 / (steps_per_beat as f64);
    let total_steps = (max_beats * (steps_per_beat as f64)).round() as usize;
    let mut error = wrap_phase_error(initial_phase_error);
    let mut integral = 0.0_f64;

    for _ in 0..total_steps {
        integral += error * dt;
        let nudge = (kp * error + ki * integral).clamp(-max_nudge_ratio, max_nudge_ratio);
        error = wrap_phase_error(error - nudge * dt);
        if error.abs() < DEFAULT_PHASE_CONVERGENCE_TOLERANCE {
            return Ok((error, true));
        }
    }

    Ok((error, error.abs() < DEFAULT_PHASE_CONVERGENCE_TOLERANCE))
}
