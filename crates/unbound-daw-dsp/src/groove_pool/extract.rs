use unbound_daw_core::groove_pool::{
    GrooveGrid, GrooveId, GroovePoint, GroovePoolError, GrooveSourceKind, GrooveTemplate,
    MAX_DURATION_SCALE, MAX_GROOVE_STEPS, MAX_TIMING_OFFSET_TICKS, MAX_VELOCITY_SCALE,
    MIN_DURATION_SCALE, MIN_GROOVE_STEPS, validate_groove_template,
};
use unbound_daw_core::model::MidiClip;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{PPQ, Tick};

use crate::stretch::{TransientDetectorConfig, detect_transients};
use crate::tempo::TempoIntegrator;

use super::error::GrooveDspError;

const MIN_EXTRACTED_VELOCITY_SCALE: f64 = 0.1;

#[derive(Debug, Clone, PartialEq)]
pub struct MidiGrooveExtractConfig {
    pub id: GrooveId,
    pub name: NonEmptyString,
    pub grid: GrooveGrid,
    pub step_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioGrooveExtractConfig {
    pub id: GrooveId,
    pub name: NonEmptyString,
    pub grid: GrooveGrid,
    pub step_count: usize,
    pub clip_start_tick: Tick,
    pub transient_config: TransientDetectorConfig,
}

pub fn extract_groove_from_midi_clip(
    clip: &MidiClip,
    config: &MidiGrooveExtractConfig,
) -> Result<GrooveTemplate, GrooveDspError> {
    validate_step_count(config.step_count)?;
    if clip.notes.is_empty() {
        return Err(GrooveDspError::EmptyMidiClip);
    }

    let step_ticks = config.grid.step_ticks();
    let step_ticks_f64 = step_ticks as f64;
    let half_step = step_ticks / 2;

    let mut offset_sums = vec![0.0_f64; config.step_count];
    let mut velocity_sums = vec![0.0_f64; config.step_count];
    let mut duration_ratio_sums = vec![0.0_f64; config.step_count];
    let mut counts = vec![0_u64; config.step_count];
    let mut total_velocity = 0.0_f64;
    let mut total_notes = 0_u64;

    for note in clip.notes.values() {
        let start = note.start_offset.get();
        let grid_index = start.saturating_add(half_step) / step_ticks;
        let grid_tick = grid_index.saturating_mul(step_ticks);
        let raw_offset = (i128::from(start) - i128::from(grid_tick)).clamp(
            -i128::from(MAX_TIMING_OFFSET_TICKS),
            i128::from(MAX_TIMING_OFFSET_TICKS),
        ) as f64;
        let step = (grid_index as usize) % config.step_count;

        let vel = f64::from(note.velocity.get());
        let dur_ratio = ((note.duration.get() as f64) / step_ticks_f64)
            .clamp(MIN_DURATION_SCALE, MAX_DURATION_SCALE);

        offset_sums[step] += raw_offset;
        velocity_sums[step] += vel;
        duration_ratio_sums[step] += dur_ratio;
        counts[step] += 1;

        total_velocity += vel;
        total_notes += 1;
    }

    let global_mean_velocity = if total_notes > 0 {
        (total_velocity / (total_notes as f64)).max(1.0)
    } else {
        1.0
    };

    let mut points = Vec::with_capacity(config.step_count);
    for step in 0..config.step_count {
        let count = counts[step];
        if count == 0 {
            points.push(GroovePoint::neutral());
            continue;
        }
        let denom = count as f64;
        let mean_offset = (offset_sums[step] / denom).round().clamp(
            -(MAX_TIMING_OFFSET_TICKS as f64),
            MAX_TIMING_OFFSET_TICKS as f64,
        ) as i64;
        let mean_vel_scale = ((velocity_sums[step] / denom) / global_mean_velocity)
            .clamp(MIN_EXTRACTED_VELOCITY_SCALE, MAX_VELOCITY_SCALE);
        let mean_dur_scale =
            (duration_ratio_sums[step] / denom).clamp(MIN_DURATION_SCALE, MAX_DURATION_SCALE);
        points.push(GroovePoint::new(
            mean_offset,
            mean_vel_scale,
            mean_dur_scale,
        ));
    }

    let template = GrooveTemplate {
        id: config.id.clone(),
        name: config.name.clone(),
        grid: config.grid,
        source: GrooveSourceKind::ExtractedMidi,
        points,
    };
    validate_groove_template(&template)?;
    Ok(template)
}

pub fn extract_groove_from_stereo_audio(
    left: &[f32],
    right: &[f32],
    tempo: &TempoIntegrator,
    config: &AudioGrooveExtractConfig,
) -> Result<GrooveTemplate, GrooveDspError> {
    validate_step_count(config.step_count)?;
    if left.len() != right.len() {
        return Err(GrooveDspError::ChannelLengthMismatch {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    if left.is_empty() {
        return Err(GrooveDspError::EmptyAudioBuffer);
    }
    let tempo_hz = tempo.sample_rate().get();
    if tempo_hz != config.transient_config.sample_rate_hz {
        return Err(GrooveDspError::SampleRateMismatch {
            tempo_hz,
            detector_hz: config.transient_config.sample_rate_hz,
        });
    }

    let markers = detect_transients(left, right, &config.transient_config)?;
    if markers.is_empty() {
        return Err(GrooveDspError::NoTransientsDetected);
    }

    let step_ticks_f64 = config.grid.step_ticks() as f64;
    let clip_start_ticks_f64 = config.clip_start_tick.get() as f64;
    let clip_start_seconds = tempo.beat_to_seconds(clip_start_ticks_f64 / (PPQ as f64));
    let inv_sr = 1.0 / f64::from(tempo_hz);

    let mut offset_sums = vec![0.0_f64; config.step_count];
    let mut strength_sums = vec![0.0_f64; config.step_count];
    let mut counts = vec![0_u64; config.step_count];
    let mut total_strength = 0.0_f64;
    let mut total_markers = 0_u64;

    for marker in markers {
        let abs_seconds = clip_start_seconds + (marker.sample_frame as f64) * inv_sr;
        let abs_beat = tempo.seconds_to_beat(abs_seconds);
        let rel_tick = (abs_beat * (PPQ as f64) - clip_start_ticks_f64).max(0.0);
        let grid_index = (rel_tick / step_ticks_f64).round().max(0.0) as u64;
        let raw_offset = (rel_tick - (grid_index as f64) * step_ticks_f64).clamp(
            -(MAX_TIMING_OFFSET_TICKS as f64),
            MAX_TIMING_OFFSET_TICKS as f64,
        );
        let step = (grid_index as usize) % config.step_count;
        let strength = if marker.strength.is_finite() && marker.strength > 0.0 {
            marker.strength
        } else {
            1.0
        };

        offset_sums[step] += raw_offset;
        strength_sums[step] += strength;
        counts[step] += 1;

        total_strength += strength;
        total_markers += 1;
    }

    let global_mean_strength = if total_markers > 0 {
        (total_strength / (total_markers as f64)).max(1e-9)
    } else {
        1.0
    };

    let mut points = Vec::with_capacity(config.step_count);
    for step in 0..config.step_count {
        let count = counts[step];
        if count == 0 {
            points.push(GroovePoint::neutral());
            continue;
        }
        let denom = count as f64;
        let mean_offset = (offset_sums[step] / denom).round().clamp(
            -(MAX_TIMING_OFFSET_TICKS as f64),
            MAX_TIMING_OFFSET_TICKS as f64,
        ) as i64;
        let mean_vel_scale = ((strength_sums[step] / denom) / global_mean_strength)
            .clamp(MIN_EXTRACTED_VELOCITY_SCALE, MAX_VELOCITY_SCALE);
        points.push(GroovePoint::new(mean_offset, mean_vel_scale, 1.0));
    }

    let template = GrooveTemplate {
        id: config.id.clone(),
        name: config.name.clone(),
        grid: config.grid,
        source: GrooveSourceKind::ExtractedAudio,
        points,
    };
    validate_groove_template(&template)?;
    Ok(template)
}

fn validate_step_count(step_count: usize) -> Result<(), GrooveDspError> {
    if !(MIN_GROOVE_STEPS..=MAX_GROOVE_STEPS).contains(&step_count) {
        return Err(GrooveDspError::Core(GroovePoolError::InvalidStepCount {
            count: step_count,
        }));
    }
    Ok(())
}
