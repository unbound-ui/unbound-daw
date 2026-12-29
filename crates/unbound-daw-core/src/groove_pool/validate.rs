use crate::freeze::TrackFreezeState;
use crate::id::{ClipId, TrackId};
use crate::model::{MidiClip, Project};

use super::types::{
    GrooveBinding, GroovePoint, GroovePoolError, GroovePoolState, GrooveTemplate,
    MAX_DURATION_SCALE, MAX_GROOVE_NAME_LEN, MAX_GROOVE_STEPS, MAX_HUMANIZE_TIMING_TICKS,
    MAX_HUMANIZE_VELOCITY, MAX_TIMING_OFFSET_TICKS, MAX_VELOCITY_SCALE, MIN_DURATION_SCALE,
    MIN_GROOVE_STEPS, MIN_VELOCITY_SCALE,
};

pub fn ensure_track_not_frozen(
    project: &Project,
    track_id: TrackId,
) -> Result<(), GroovePoolError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(GroovePoolError::TrackNotFound(track_id))?;
    if matches!(track.freeze_state, TrackFreezeState::Frozen(_)) {
        return Err(GroovePoolError::TrackFrozen(track_id));
    }
    Ok(())
}

pub fn find_midi_clip_with_track(
    project: &Project,
    clip_id: ClipId,
) -> Option<(TrackId, &MidiClip)> {
    for (&track_id, track) in &project.tracks {
        if let Some(clip) = track.clips.get(&clip_id) {
            return Some((track_id, clip));
        }
    }
    None
}

pub fn validate_groove_point(step: usize, point: &GroovePoint) -> Result<(), GroovePoolError> {
    if point.timing_offset_ticks.abs() > MAX_TIMING_OFFSET_TICKS {
        return Err(GroovePoolError::InvalidGroovePoint {
            step,
            field: "timing_offset_ticks",
            value: point.timing_offset_ticks.to_string(),
        });
    }
    if !point.velocity_scale.is_finite()
        || !(MIN_VELOCITY_SCALE..=MAX_VELOCITY_SCALE).contains(&point.velocity_scale)
    {
        return Err(GroovePoolError::InvalidGroovePoint {
            step,
            field: "velocity_scale",
            value: point.velocity_scale.to_string(),
        });
    }
    if !point.duration_scale.is_finite()
        || !(MIN_DURATION_SCALE..=MAX_DURATION_SCALE).contains(&point.duration_scale)
    {
        return Err(GroovePoolError::InvalidGroovePoint {
            step,
            field: "duration_scale",
            value: point.duration_scale.to_string(),
        });
    }
    Ok(())
}

pub fn validate_groove_template(template: &GrooveTemplate) -> Result<(), GroovePoolError> {
    if template.name.as_str().len() > MAX_GROOVE_NAME_LEN {
        return Err(GroovePoolError::InvalidGrooveName {
            name: template.name.as_str().to_string(),
        });
    }
    if !(MIN_GROOVE_STEPS..=MAX_GROOVE_STEPS).contains(&template.points.len()) {
        return Err(GroovePoolError::InvalidStepCount {
            count: template.points.len(),
        });
    }
    for (step, point) in template.points.iter().enumerate() {
        validate_groove_point(step, point)?;
    }
    Ok(())
}

pub fn validate_groove_binding(binding: &GrooveBinding) -> Result<(), GroovePoolError> {
    validate_unit_param("quantize_amount", binding.quantize_amount)?;
    validate_unit_param("timing_amount", binding.timing_amount)?;
    validate_unit_param("velocity_amount", binding.velocity_amount)?;
    if binding.humanize_timing_ticks > MAX_HUMANIZE_TIMING_TICKS {
        return Err(GroovePoolError::InvalidBindingParam {
            field: "humanize_timing_ticks",
            value: binding.humanize_timing_ticks.to_string(),
        });
    }
    if binding.humanize_velocity > MAX_HUMANIZE_VELOCITY {
        return Err(GroovePoolError::InvalidBindingParam {
            field: "humanize_velocity",
            value: binding.humanize_velocity.to_string(),
        });
    }
    Ok(())
}

pub fn validate_groove_pool_state(
    project: &Project,
    state: &GroovePoolState,
) -> Result<(), GroovePoolError> {
    for (id, template) in &state.templates {
        if &template.id != id {
            return Err(GroovePoolError::InvalidGrooveId {
                id: template.id.to_string(),
                reason: format!("map key '{id}' does not match template id"),
            });
        }
        validate_groove_template(template)?;
    }
    for (&clip_id, binding) in &state.bindings {
        if find_midi_clip_with_track(project, clip_id).is_none() {
            return Err(GroovePoolError::OrphanBindingClip(clip_id));
        }
        validate_groove_binding(binding)?;
        if !state.templates.contains_key(&binding.groove_id) {
            return Err(GroovePoolError::TemplateNotFound(
                binding.groove_id.to_string(),
            ));
        }
    }
    Ok(())
}

fn validate_unit_param(field: &'static str, value: f64) -> Result<(), GroovePoolError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(GroovePoolError::InvalidBindingParam {
            field,
            value: value.to_string(),
        });
    }
    Ok(())
}
