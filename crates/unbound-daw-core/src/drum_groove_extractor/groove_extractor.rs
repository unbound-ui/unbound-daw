use serde::{Deserialize, Serialize};

use crate::tempo_map::TempoMap;
use crate::timebase::{PPQ, Tick};

use super::{
    DrumGrooveExtractorError, ExtractedDrumMidiTrack, MAX_SWING_RATIO, MIN_SWING_RATIO,
    SCHEMA_VERSION, sanitize_clamped_f64,
};

pub const MIN_PATTERN_STEPS: usize = 1;
pub const MAX_PATTERN_STEPS: usize = 64;
pub const DEFAULT_PATTERN_STEPS: usize = 16;
pub const DEFAULT_MAX_TIMING_OFFSET_TICKS: i64 = (PPQ / 2) as i64;
pub const MIN_GROOVE_VELOCITY_SCALE: f64 = 0.0;
pub const MAX_GROOVE_VELOCITY_SCALE: f64 = 2.0;
pub const DEFAULT_GROOVE_DURATION_SCALE: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrumGrooveGrid {
    Eighth,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
}

impl DrumGrooveGrid {
    pub const fn step_ticks(self) -> u64 {
        match self {
            Self::Eighth => PPQ / 2,
            Self::Sixteenth => PPQ / 4,
            Self::SixteenthTriplet => PPQ / 6,
            Self::ThirtySecond => PPQ / 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrooveExtractorConfig {
    pub template_id: String,
    pub template_name: String,
    pub grid: DrumGrooveGrid,
    pub pattern_steps: usize,
    pub max_timing_offset_ticks: i64,
    pub reference_velocity: f64,
    pub normalize_velocity_to_mean: bool,
}

impl Default for GrooveExtractorConfig {
    fn default() -> Self {
        Self {
            template_id: "extracted_drum_groove".to_string(),
            template_name: "Extracted Drum Groove".to_string(),
            grid: DrumGrooveGrid::Sixteenth,
            pattern_steps: DEFAULT_PATTERN_STEPS,
            max_timing_offset_ticks: DEFAULT_MAX_TIMING_OFFSET_TICKS,
            reference_velocity: 100.0,
            normalize_velocity_to_mean: true,
        }
    }
}

impl GrooveExtractorConfig {
    pub fn validate(&self) -> Result<(), DrumGrooveExtractorError> {
        if self.template_id.trim().is_empty() || self.template_id.len() > 64 {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "template_id must be non-empty and at most 64 bytes".to_string(),
            ));
        }
        if self.template_name.trim().is_empty() || self.template_name.len() > 96 {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "template_name must be non-empty and at most 96 bytes".to_string(),
            ));
        }
        if !(MIN_PATTERN_STEPS..=MAX_PATTERN_STEPS).contains(&self.pattern_steps) {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "pattern_steps must be within 1..=64".to_string(),
            ));
        }
        if self.max_timing_offset_ticks <= 0
            || self.max_timing_offset_ticks > DEFAULT_MAX_TIMING_OFFSET_TICKS
        {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "max_timing_offset_ticks must be within 1..=480".to_string(),
            ));
        }
        if !self.reference_velocity.is_finite()
            || self.reference_velocity < 1.0
            || self.reference_velocity > 127.0
        {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "reference_velocity must be finite and within 1.0..=127.0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExtractedGrooveStep {
    pub step_index: usize,
    pub timing_offset_ticks: i64,
    pub timing_offset_ms: f64,
    pub velocity_scale: f64,
    pub duration_scale: f64,
    pub hit_count: u64,
    pub mean_velocity: f64,
}

impl ExtractedGrooveStep {
    pub const fn neutral(step_index: usize) -> Self {
        Self {
            step_index,
            timing_offset_ticks: 0,
            timing_offset_ms: 0.0,
            velocity_scale: 1.0,
            duration_scale: DEFAULT_GROOVE_DURATION_SCALE,
            hit_count: 0,
            mean_velocity: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtractedDrumGrooveTemplate {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub grid: DrumGrooveGrid,
    pub ppq: u64,
    pub pattern_steps: usize,
    pub swing_ratio: f64,
    pub mean_abs_timing_offset_ticks: f64,
    pub mean_abs_timing_offset_ms: f64,
    pub accent_velocity_ratio: f64,
    pub steps: Vec<ExtractedGrooveStep>,
}

#[derive(Debug, Clone, Copy, Default)]
struct StepAccumulator {
    offset_ticks_sum: f64,
    offset_ms_sum: f64,
    velocity_sum: f64,
    count: u64,
}

pub fn extract_drum_groove(
    midi_track: &ExtractedDrumMidiTrack,
    tempo_map: &TempoMap,
    config: &GrooveExtractorConfig,
) -> Result<ExtractedDrumGrooveTemplate, DrumGrooveExtractorError> {
    config.validate()?;
    tempo_map.validate()?;

    let step_ticks = config.grid.step_ticks();
    let pair_ticks = step_ticks.saturating_mul(2);
    let step_count = config.pattern_steps;

    let mut accumulators = vec![StepAccumulator::default(); step_count];
    let mut even_phase_sum = 0.0_f64;
    let mut even_phase_count = 0_u64;
    let mut odd_phase_sum = 0.0_f64;
    let mut odd_phase_count = 0_u64;

    let mut total_vel_sum = 0.0_f64;
    let mut total_vel_count = 0_u64;

    for note in &midi_track.notes {
        let pair_index = note.start_tick / pair_ticks;
        let rem_ticks = note.start_tick % pair_ticks;
        let phase = (rem_ticks as f64) / (pair_ticks as f64);

        let (abs_step, offset_ticks_f64) = if phase < 0.25 {
            even_phase_sum += phase;
            even_phase_count += 1;
            (pair_index.saturating_mul(2), phase * (pair_ticks as f64))
        } else if phase >= 0.875 {
            let signed_phase = phase - 1.0;
            even_phase_sum += signed_phase;
            even_phase_count += 1;
            (
                pair_index.saturating_mul(2).saturating_add(2),
                signed_phase * (pair_ticks as f64),
            )
        } else {
            odd_phase_sum += phase;
            odd_phase_count += 1;
            (
                pair_index.saturating_mul(2).saturating_add(1),
                (phase - 0.5) * (pair_ticks as f64),
            )
        };

        let clamped_offset_ticks = sanitize_clamped_f64(
            offset_ticks_f64,
            -(config.max_timing_offset_ticks as f64),
            config.max_timing_offset_ticks as f64,
            0.0,
        );

        let bpm = tempo_map.bpm_at(Tick::new(note.start_tick)).max(1.0);
        let ms_per_tick = 60_000.0 / (bpm * (PPQ as f64));
        let offset_ms = clamped_offset_ticks * ms_per_tick;

        let step_idx = (abs_step as usize) % step_count;
        let acc = &mut accumulators[step_idx];
        acc.offset_ticks_sum += clamped_offset_ticks;
        acc.offset_ms_sum += offset_ms;
        acc.velocity_sum += f64::from(note.velocity);
        acc.count += 1;

        total_vel_sum += f64::from(note.velocity);
        total_vel_count += 1;
    }

    let velocity_denom = if config.normalize_velocity_to_mean && total_vel_count > 0 {
        (total_vel_sum / (total_vel_count as f64)).max(1.0)
    } else {
        config.reference_velocity
    };

    let swing_ratio = if odd_phase_count > 0 {
        let mean_odd = odd_phase_sum / (odd_phase_count as f64);
        let mean_even = if even_phase_count > 0 {
            even_phase_sum / (even_phase_count as f64)
        } else {
            0.0
        };
        sanitize_clamped_f64(mean_odd - mean_even, MIN_SWING_RATIO, MAX_SWING_RATIO, 0.50)
    } else {
        0.50
    };

    let mut steps = Vec::with_capacity(step_count);
    let mut abs_ticks_sum = 0.0_f64;
    let mut abs_ms_sum = 0.0_f64;
    let mut populated_steps = 0_u64;
    let mut strong_vel_sum = 0.0_f64;
    let mut strong_vel_count = 0_u64;
    let mut weak_vel_sum = 0.0_f64;
    let mut weak_vel_count = 0_u64;

    for (idx, acc) in accumulators.iter().enumerate() {
        if acc.count == 0 {
            steps.push(ExtractedGrooveStep::neutral(idx));
            continue;
        }
        let count_f = acc.count as f64;
        let mean_ticks = (acc.offset_ticks_sum / count_f).round() as i64;
        let clamped_ticks = mean_ticks.clamp(
            -config.max_timing_offset_ticks,
            config.max_timing_offset_ticks,
        );
        let mean_ms = sanitize_clamped_f64(acc.offset_ms_sum / count_f, -5_000.0, 5_000.0, 0.0);
        let mean_vel = acc.velocity_sum / count_f;
        let vel_scale = sanitize_clamped_f64(
            mean_vel / velocity_denom,
            MIN_GROOVE_VELOCITY_SCALE,
            MAX_GROOVE_VELOCITY_SCALE,
            1.0,
        );

        abs_ticks_sum += (clamped_ticks as f64).abs();
        abs_ms_sum += mean_ms.abs();
        populated_steps += 1;

        if idx % 2 == 0 {
            strong_vel_sum += mean_vel;
            strong_vel_count += 1;
        } else {
            weak_vel_sum += mean_vel;
            weak_vel_count += 1;
        }

        steps.push(ExtractedGrooveStep {
            step_index: idx,
            timing_offset_ticks: clamped_ticks,
            timing_offset_ms: mean_ms,
            velocity_scale: vel_scale,
            duration_scale: DEFAULT_GROOVE_DURATION_SCALE,
            hit_count: acc.count,
            mean_velocity: mean_vel,
        });
    }

    let mean_abs_timing_offset_ticks = if populated_steps > 0 {
        abs_ticks_sum / (populated_steps as f64)
    } else {
        0.0
    };
    let mean_abs_timing_offset_ms = if populated_steps > 0 {
        abs_ms_sum / (populated_steps as f64)
    } else {
        0.0
    };

    let accent_velocity_ratio = if strong_vel_count > 0 && weak_vel_count > 0 {
        let strong_avg = strong_vel_sum / (strong_vel_count as f64);
        let weak_avg = (weak_vel_sum / (weak_vel_count as f64)).max(1.0);
        sanitize_clamped_f64(strong_avg / weak_avg, 0.0, 10.0, 1.0)
    } else {
        1.0
    };

    Ok(ExtractedDrumGrooveTemplate {
        schema_version: SCHEMA_VERSION,
        id: config.template_id.clone(),
        name: config.template_name.clone(),
        grid: config.grid,
        ppq: PPQ,
        pattern_steps: step_count,
        swing_ratio,
        mean_abs_timing_offset_ticks,
        mean_abs_timing_offset_ms,
        accent_velocity_ratio,
        steps,
    })
}
