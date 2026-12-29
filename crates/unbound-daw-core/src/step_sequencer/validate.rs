use std::collections::BTreeSet;

use crate::id::TrackId;
use crate::model::Project;

use super::types::{
    MAX_GATE_RATIO, MAX_PITCH_OFFSET, MAX_PROBABILITY, MAX_RATCHET_COUNT, MAX_STEP_COUNT_U8,
    MAX_SWING, MIN_GATE_RATIO, MIN_PITCH_OFFSET, MIN_PROBABILITY, MIN_RATCHET_COUNT,
    MIN_STEP_COUNT, MIN_SWING, ProjectStepSequencerState, StepCell, StepDivision, StepLane,
    StepLaneId, StepPattern, StepSequencerError,
};

pub fn ensure_track_not_frozen(
    project: &Project,
    track_id: TrackId,
) -> Result<(), StepSequencerError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(StepSequencerError::TrackNotFound(track_id))?;
    if track.freeze_state.is_frozen() {
        return Err(StepSequencerError::TrackFrozenWriteProtected { track_id });
    }
    Ok(())
}

pub fn validate_swing(value: f64) -> Result<(), StepSequencerError> {
    if !value.is_finite() || !(MIN_SWING..=MAX_SWING).contains(&value) {
        return Err(StepSequencerError::InvalidSwing { value });
    }
    Ok(())
}

pub fn validate_step_cell(
    cell: &StepCell,
    division: StepDivision,
) -> Result<(), StepSequencerError> {
    if !cell.probability.is_finite()
        || !(MIN_PROBABILITY..=MAX_PROBABILITY).contains(&cell.probability)
    {
        return Err(StepSequencerError::InvalidProbability {
            value: cell.probability,
        });
    }
    if !(MIN_RATCHET_COUNT..=MAX_RATCHET_COUNT).contains(&cell.ratchet_count) {
        return Err(StepSequencerError::InvalidRatchetCount {
            value: cell.ratchet_count,
        });
    }
    let max_micro = division.max_micro_timing_ticks();
    let min_micro = -max_micro;
    if !(min_micro..=max_micro).contains(&cell.micro_timing_ticks) {
        return Err(StepSequencerError::MicroTimingOutOfRange {
            value: cell.micro_timing_ticks,
            min: min_micro,
            max: max_micro,
        });
    }
    if !(MIN_PITCH_OFFSET..=MAX_PITCH_OFFSET).contains(&cell.pitch_offset) {
        return Err(StepSequencerError::InvalidPitchOffset {
            value: cell.pitch_offset,
        });
    }
    if !cell.gate_ratio.is_finite() || !(MIN_GATE_RATIO..=MAX_GATE_RATIO).contains(&cell.gate_ratio)
    {
        return Err(StepSequencerError::InvalidGateRatio {
            value: cell.gate_ratio,
        });
    }
    Ok(())
}

pub fn validate_step_lane(lane: &StepLane) -> Result<(), StepSequencerError> {
    if !(MIN_STEP_COUNT..=MAX_STEP_COUNT_U8).contains(&lane.step_count) {
        return Err(StepSequencerError::InvalidStepCount {
            lane_id: lane.id,
            value: lane.step_count,
        });
    }
    if let Some(swing) = lane.swing_override {
        validate_swing(swing)?;
    }
    for cell in &lane.steps {
        validate_step_cell(cell, lane.division)?;
    }
    Ok(())
}

pub fn validate_step_pattern_standalone(pattern: &StepPattern) -> Result<(), StepSequencerError> {
    validate_swing(pattern.swing)?;
    let mut seen_lanes: BTreeSet<StepLaneId> = BTreeSet::new();
    for lane in &pattern.lanes {
        if !seen_lanes.insert(lane.id) {
            return Err(StepSequencerError::DuplicateLaneId {
                pattern_id: pattern.id,
                lane_id: lane.id,
            });
        }
        validate_step_lane(lane)?;
    }
    Ok(())
}

pub fn validate_step_pattern(
    project: &Project,
    pattern: &StepPattern,
) -> Result<(), StepSequencerError> {
    if !project.tracks.contains_key(&pattern.track_id) {
        return Err(StepSequencerError::TrackNotFound(pattern.track_id));
    }
    validate_step_pattern_standalone(pattern)
}

pub fn validate_project_step_sequencer(
    project: &Project,
    state: &ProjectStepSequencerState,
) -> Result<(), StepSequencerError> {
    for (&key, pattern) in &state.patterns {
        if key != pattern.id {
            return Err(StepSequencerError::PatternIdMismatch {
                key,
                pattern_id: pattern.id,
            });
        }
        validate_step_pattern(project, pattern)?;
    }
    Ok(())
}
