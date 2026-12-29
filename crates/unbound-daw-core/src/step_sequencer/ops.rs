use crate::id::TrackId;
use crate::model::Project;

use super::convert::bake_pattern_to_midi_clip;
use super::types::{
    BakedClipRecord, MAX_STEP_COUNT_U8, MIN_STEP_COUNT, ProjectStepSequencerState,
    STEP_SEQUENCER_EXTENSION_KEY, StepCell, StepPattern, StepPatternId, StepSequencerCommand,
    StepSequencerError, StepSequencerUndoRecord,
};
use super::validate::{
    ensure_track_not_frozen, validate_project_step_sequencer, validate_step_cell,
    validate_step_lane, validate_step_pattern, validate_swing,
};

pub fn load_project_step_sequencer(
    project: &Project,
) -> Result<ProjectStepSequencerState, StepSequencerError> {
    let Some(raw) = project.extra_fields.get(STEP_SEQUENCER_EXTENSION_KEY) else {
        return Ok(ProjectStepSequencerState::default());
    };
    let state: ProjectStepSequencerState = serde_json::from_value(raw.clone()).map_err(|err| {
        StepSequencerError::InvalidExtensionPayload {
            reason: err.to_string(),
        }
    })?;
    validate_project_step_sequencer(project, &state)?;
    Ok(state)
}

pub fn store_project_step_sequencer(
    project: &mut Project,
    state: &ProjectStepSequencerState,
) -> Result<(), StepSequencerError> {
    validate_project_step_sequencer(project, state)?;
    if state.is_empty() {
        project.extra_fields.remove(STEP_SEQUENCER_EXTENSION_KEY);
    } else {
        let value = serde_json::to_value(state).map_err(|err| {
            StepSequencerError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?;
        project
            .extra_fields
            .insert(STEP_SEQUENCER_EXTENSION_KEY.to_string(), value);
    }
    Ok(())
}

pub fn step_pattern(
    project: &Project,
    pattern_id: StepPatternId,
) -> Result<Option<StepPattern>, StepSequencerError> {
    let state = load_project_step_sequencer(project)?;
    Ok(state.patterns.get(&pattern_id).cloned())
}

pub fn apply_step_sequencer_command(
    project: &mut Project,
    command: &StepSequencerCommand,
) -> Result<StepSequencerUndoRecord, StepSequencerError> {
    let before_state = load_project_step_sequencer(project)?;
    let track_id = resolve_command_track_id(&before_state, command)?;
    ensure_track_not_frozen(project, track_id)?;

    let mut after_state = before_state.clone();
    let mut baked_clip: Option<BakedClipRecord> = None;

    match command {
        StepSequencerCommand::CreatePattern { pattern } => {
            if after_state.patterns.contains_key(&pattern.id) {
                return Err(StepSequencerError::DuplicatePatternId(pattern.id));
            }
            validate_step_pattern(project, pattern)?;
            after_state.patterns.insert(pattern.id, pattern.clone());
        }
        StepSequencerCommand::DeletePattern { pattern_id } => {
            if after_state.patterns.remove(pattern_id).is_none() {
                return Err(StepSequencerError::PatternNotFound(*pattern_id));
            }
        }
        StepSequencerCommand::UpdatePatternSettings {
            pattern_id,
            name,
            resolution,
            division,
            swing,
        } => {
            validate_swing(*swing)?;
            let pattern = after_state
                .patterns
                .get_mut(pattern_id)
                .ok_or(StepSequencerError::PatternNotFound(*pattern_id))?;
            pattern.name = name.clone();
            pattern.resolution = *resolution;
            pattern.division = *division;
            pattern.swing = *swing;
        }
        StepSequencerCommand::AddLane { pattern_id, lane } => {
            validate_step_lane(lane)?;
            let pattern = after_state
                .patterns
                .get_mut(pattern_id)
                .ok_or(StepSequencerError::PatternNotFound(*pattern_id))?;
            if pattern.lanes.iter().any(|existing| existing.id == lane.id) {
                return Err(StepSequencerError::DuplicateLaneId {
                    pattern_id: *pattern_id,
                    lane_id: lane.id,
                });
            }
            pattern.lanes.push(lane.as_ref().clone());
        }
        StepSequencerCommand::RemoveLane {
            pattern_id,
            lane_id,
        } => {
            let pattern = after_state
                .patterns
                .get_mut(pattern_id)
                .ok_or(StepSequencerError::PatternNotFound(*pattern_id))?;
            let pos = pattern
                .lanes
                .iter()
                .position(|lane| lane.id == *lane_id)
                .ok_or(StepSequencerError::LaneNotFound {
                    pattern_id: *pattern_id,
                    lane_id: *lane_id,
                })?;
            pattern.lanes.remove(pos);
        }
        StepSequencerCommand::UpdateLaneSettings {
            pattern_id,
            lane_id,
            name,
            pitch,
            division,
            swing_override,
            mute,
            solo,
        } => {
            if let Some(swing) = swing_override {
                validate_swing(*swing)?;
            }
            let pattern = after_state
                .patterns
                .get_mut(pattern_id)
                .ok_or(StepSequencerError::PatternNotFound(*pattern_id))?;
            let lane = pattern
                .lanes
                .iter_mut()
                .find(|lane| lane.id == *lane_id)
                .ok_or(StepSequencerError::LaneNotFound {
                    pattern_id: *pattern_id,
                    lane_id: *lane_id,
                })?;
            let max_micro = division.max_micro_timing_ticks();
            for cell in &mut lane.steps {
                cell.micro_timing_ticks = cell.micro_timing_ticks.clamp(-max_micro, max_micro);
            }
            lane.name = name.clone();
            lane.pitch = *pitch;
            lane.division = *division;
            lane.swing_override = *swing_override;
            lane.mute = *mute;
            lane.solo = *solo;
            validate_step_lane(lane)?;
        }
        StepSequencerCommand::SetLaneStepCount {
            pattern_id,
            lane_id,
            step_count,
        } => {
            if !(MIN_STEP_COUNT..=MAX_STEP_COUNT_U8).contains(step_count) {
                return Err(StepSequencerError::InvalidStepCount {
                    lane_id: *lane_id,
                    value: *step_count,
                });
            }
            let pattern = after_state
                .patterns
                .get_mut(pattern_id)
                .ok_or(StepSequencerError::PatternNotFound(*pattern_id))?;
            let lane = pattern
                .lanes
                .iter_mut()
                .find(|lane| lane.id == *lane_id)
                .ok_or(StepSequencerError::LaneNotFound {
                    pattern_id: *pattern_id,
                    lane_id: *lane_id,
                })?;
            lane.step_count = *step_count;
        }
        StepSequencerCommand::SetStepCell {
            pattern_id,
            lane_id,
            step_index,
            cell,
        } => {
            let pattern = after_state
                .patterns
                .get_mut(pattern_id)
                .ok_or(StepSequencerError::PatternNotFound(*pattern_id))?;
            let lane = pattern
                .lanes
                .iter_mut()
                .find(|lane| lane.id == *lane_id)
                .ok_or(StepSequencerError::LaneNotFound {
                    pattern_id: *pattern_id,
                    lane_id: *lane_id,
                })?;
            if *step_index >= lane.step_count as usize {
                return Err(StepSequencerError::StepIndexOutOfBounds {
                    lane_id: *lane_id,
                    step_index: *step_index,
                    step_count: lane.step_count,
                });
            }
            validate_step_cell(cell, lane.division)?;
            lane.steps[*step_index] = *cell;
        }
        StepSequencerCommand::BatchSetStepCells {
            pattern_id,
            lane_id,
            updates,
        } => {
            let pattern = after_state
                .patterns
                .get_mut(pattern_id)
                .ok_or(StepSequencerError::PatternNotFound(*pattern_id))?;
            let lane = pattern
                .lanes
                .iter_mut()
                .find(|lane| lane.id == *lane_id)
                .ok_or(StepSequencerError::LaneNotFound {
                    pattern_id: *pattern_id,
                    lane_id: *lane_id,
                })?;
            for update in updates {
                if update.step_index >= lane.step_count as usize {
                    return Err(StepSequencerError::StepIndexOutOfBounds {
                        lane_id: *lane_id,
                        step_index: update.step_index,
                        step_count: lane.step_count,
                    });
                }
                validate_step_cell(&update.cell, lane.division)?;
            }
            for update in updates {
                lane.steps[update.step_index] = update.cell;
            }
        }
        StepSequencerCommand::ClearLane {
            pattern_id,
            lane_id,
        } => {
            let pattern = after_state
                .patterns
                .get_mut(pattern_id)
                .ok_or(StepSequencerError::PatternNotFound(*pattern_id))?;
            let lane = pattern
                .lanes
                .iter_mut()
                .find(|lane| lane.id == *lane_id)
                .ok_or(StepSequencerError::LaneNotFound {
                    pattern_id: *pattern_id,
                    lane_id: *lane_id,
                })?;
            for cell in &mut lane.steps {
                *cell = StepCell::inactive();
            }
        }
        StepSequencerCommand::ShiftLane {
            pattern_id,
            lane_id,
            offset,
        } => {
            let pattern = after_state
                .patterns
                .get_mut(pattern_id)
                .ok_or(StepSequencerError::PatternNotFound(*pattern_id))?;
            let lane = pattern
                .lanes
                .iter_mut()
                .find(|lane| lane.id == *lane_id)
                .ok_or(StepSequencerError::LaneNotFound {
                    pattern_id: *pattern_id,
                    lane_id: *lane_id,
                })?;
            let len = lane.step_count as usize;
            if len > 1 {
                let shift = offset.rem_euclid(len as i32) as usize;
                lane.steps[..len].rotate_right(shift);
            }
        }
        StepSequencerCommand::BakePatternToMidiClip {
            pattern_id,
            start_tick,
            target_bars,
            seed,
        } => {
            let pattern = after_state
                .patterns
                .get(pattern_id)
                .ok_or(StepSequencerError::PatternNotFound(*pattern_id))?;
            let before_id_allocator = project.id_allocator.clone();
            let mut next_id_allocator = before_id_allocator.clone();
            let clip = bake_pattern_to_midi_clip(
                pattern,
                *start_tick,
                *target_bars,
                *seed,
                &mut next_id_allocator,
            )?;
            let new_range = clip
                .tick_range()
                .map_err(|_| StepSequencerError::TimingOverflow)?;
            let track = project
                .tracks
                .get(&track_id)
                .ok_or(StepSequencerError::TrackNotFound(track_id))?;
            for existing in track.clips.values() {
                if let Ok(existing_range) = existing.tick_range()
                    && existing_range.overlaps(new_range)
                {
                    return Err(StepSequencerError::ClipRangeOverlap {
                        track_id,
                        conflicting_clip_id: existing.id,
                    });
                }
            }
            baked_clip = Some(BakedClipRecord {
                track_id,
                clip,
                before_id_allocator,
                after_id_allocator: next_id_allocator,
            });
        }
    }

    validate_project_step_sequencer(project, &after_state)?;
    let encoded = if after_state.is_empty() {
        None
    } else {
        Some(serde_json::to_value(&after_state).map_err(|err| {
            StepSequencerError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?)
    };

    let previous_revision = project.revision;
    let next_revision = previous_revision
        .next()
        .map_err(|_| StepSequencerError::RevisionOverflow)?;

    if let Some(record) = &baked_clip {
        let track = project
            .tracks
            .get_mut(&record.track_id)
            .ok_or(StepSequencerError::TrackNotFound(record.track_id))?;
        track.clips.insert(record.clip.id, record.clip.clone());
        project.id_allocator = record.after_id_allocator.clone();
    }

    match encoded {
        Some(value) => {
            project
                .extra_fields
                .insert(STEP_SEQUENCER_EXTENSION_KEY.to_string(), value);
        }
        None => {
            project.extra_fields.remove(STEP_SEQUENCER_EXTENSION_KEY);
        }
    }
    project.revision = next_revision;

    Ok(StepSequencerUndoRecord {
        track_id,
        command: command.clone(),
        previous_revision,
        next_revision,
        before_state,
        after_state,
        baked_clip,
    })
}

pub fn undo_step_sequencer_record(
    project: &mut Project,
    record: &StepSequencerUndoRecord,
) -> Result<(), StepSequencerError> {
    ensure_track_not_frozen(project, record.track_id)?;
    validate_project_step_sequencer(project, &record.before_state)?;
    if let Some(baked) = &record.baked_clip {
        let track = project
            .tracks
            .get_mut(&baked.track_id)
            .ok_or(StepSequencerError::TrackNotFound(baked.track_id))?;
        track.clips.remove(&baked.clip.id);
        project.id_allocator = baked.before_id_allocator.clone();
    }
    store_project_step_sequencer(project, &record.before_state)?;
    project.revision = record.previous_revision;
    Ok(())
}

pub fn redo_step_sequencer_record(
    project: &mut Project,
    record: &StepSequencerUndoRecord,
) -> Result<(), StepSequencerError> {
    ensure_track_not_frozen(project, record.track_id)?;
    validate_project_step_sequencer(project, &record.after_state)?;
    if let Some(baked) = &record.baked_clip {
        let new_range = baked
            .clip
            .tick_range()
            .map_err(|_| StepSequencerError::TimingOverflow)?;
        let track = project
            .tracks
            .get_mut(&baked.track_id)
            .ok_or(StepSequencerError::TrackNotFound(baked.track_id))?;
        for existing in track.clips.values() {
            if let Ok(existing_range) = existing.tick_range()
                && existing_range.overlaps(new_range)
            {
                return Err(StepSequencerError::ClipRangeOverlap {
                    track_id: baked.track_id,
                    conflicting_clip_id: existing.id,
                });
            }
        }
        track.clips.insert(baked.clip.id, baked.clip.clone());
        project.id_allocator = baked.after_id_allocator.clone();
    }
    store_project_step_sequencer(project, &record.after_state)?;
    project.revision = record.next_revision;
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct StepSequencerHistory {
    undo_stack: Vec<StepSequencerUndoRecord>,
    redo_stack: Vec<StepSequencerUndoRecord>,
}

impl StepSequencerHistory {
    pub const fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn apply(
        &mut self,
        project: &mut Project,
        command: &StepSequencerCommand,
    ) -> Result<StepSequencerUndoRecord, StepSequencerError> {
        let record = apply_step_sequencer_command(project, command)?;
        self.undo_stack.push(record.clone());
        self.redo_stack.clear();
        Ok(record)
    }

    pub fn undo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<StepSequencerUndoRecord>, StepSequencerError> {
        let Some(record) = self.undo_stack.last().cloned() else {
            return Ok(None);
        };
        undo_step_sequencer_record(project, &record)?;
        self.undo_stack.pop();
        self.redo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn redo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<StepSequencerUndoRecord>, StepSequencerError> {
        let Some(record) = self.redo_stack.last().cloned() else {
            return Ok(None);
        };
        redo_step_sequencer_record(project, &record)?;
        self.redo_stack.pop();
        self.undo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
}

fn resolve_command_track_id(
    state: &ProjectStepSequencerState,
    command: &StepSequencerCommand,
) -> Result<TrackId, StepSequencerError> {
    match command {
        StepSequencerCommand::CreatePattern { pattern } => Ok(pattern.track_id),
        StepSequencerCommand::DeletePattern { pattern_id }
        | StepSequencerCommand::UpdatePatternSettings { pattern_id, .. }
        | StepSequencerCommand::AddLane { pattern_id, .. }
        | StepSequencerCommand::RemoveLane { pattern_id, .. }
        | StepSequencerCommand::UpdateLaneSettings { pattern_id, .. }
        | StepSequencerCommand::SetLaneStepCount { pattern_id, .. }
        | StepSequencerCommand::SetStepCell { pattern_id, .. }
        | StepSequencerCommand::BatchSetStepCells { pattern_id, .. }
        | StepSequencerCommand::ClearLane { pattern_id, .. }
        | StepSequencerCommand::ShiftLane { pattern_id, .. }
        | StepSequencerCommand::BakePatternToMidiClip { pattern_id, .. } => state
            .patterns
            .get(pattern_id)
            .map(|pattern| pattern.track_id)
            .ok_or(StepSequencerError::PatternNotFound(*pattern_id)),
    }
}
