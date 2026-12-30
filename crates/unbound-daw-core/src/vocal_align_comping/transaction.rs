use super::clean_segments::set_clean_segment_gain;
use super::comping_model::{apply_move_swipe_boundary, apply_quick_swipe_select};
use super::types::{
    DEFAULT_HISTORY_CAPACITY, VocalWorkbenchCommand, VocalWorkbenchError, VocalWorkbenchState,
};

#[derive(Debug, Clone, PartialEq)]
struct VocalWorkbenchHistoryEntry {
    label: String,
    before: VocalWorkbenchState,
    after: VocalWorkbenchState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalWorkbenchHistory {
    undo_stack: Vec<VocalWorkbenchHistoryEntry>,
    redo_stack: Vec<VocalWorkbenchHistoryEntry>,
    max_depth: usize,
}

impl Default for VocalWorkbenchHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl VocalWorkbenchHistory {
    pub fn new() -> Self {
        Self::with_capacity(DEFAULT_HISTORY_CAPACITY)
    }

    pub fn with_capacity(max_depth: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth,
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn last_undo_label(&self) -> Option<&str> {
        self.undo_stack.last().map(|entry| entry.label.as_str())
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn apply(
        &mut self,
        state: &mut VocalWorkbenchState,
        cmd: VocalWorkbenchCommand,
    ) -> Result<u64, VocalWorkbenchError> {
        let before = state.clone();
        let label = command_label_zh(&cmd);
        let mut staged = state.clone();
        apply_command_in_place(&mut staged, cmd)?;
        let next_revision = staged
            .revision
            .checked_add(1)
            .ok_or(VocalWorkbenchError::RevisionOverflow)?;
        staged.revision = next_revision;

        *state = staged.clone();
        if self.max_depth > 0 {
            if self.undo_stack.len() >= self.max_depth {
                self.undo_stack.remove(0);
            }
            self.undo_stack.push(VocalWorkbenchHistoryEntry {
                label,
                before,
                after: staged,
            });
        }
        self.redo_stack.clear();
        Ok(next_revision)
    }

    pub fn undo(&mut self, state: &mut VocalWorkbenchState) -> Result<bool, VocalWorkbenchError> {
        let Some(entry) = self.undo_stack.pop() else {
            return Ok(false);
        };
        *state = entry.before.clone();
        self.redo_stack.push(entry);
        Ok(true)
    }

    pub fn redo(&mut self, state: &mut VocalWorkbenchState) -> Result<bool, VocalWorkbenchError> {
        let Some(entry) = self.redo_stack.pop() else {
            return Ok(false);
        };
        *state = entry.after.clone();
        self.undo_stack.push(entry);
        Ok(true)
    }
}

fn command_label_zh(cmd: &VocalWorkbenchCommand) -> String {
    match cmd {
        VocalWorkbenchCommand::QuickSwipeSelect { .. } => "极速划选拼接".to_owned(),
        VocalWorkbenchCommand::MoveSwipeBoundary { .. } => "调整拼接边界".to_owned(),
        VocalWorkbenchCommand::SetAlignParams { .. } => "调节人声对齐参数".to_owned(),
        VocalWorkbenchCommand::SetSegmentGain { .. } => "调节呼吸齿音增益".to_owned(),
        VocalWorkbenchCommand::SetAuditionMode { .. } => "切换试听模式".to_owned(),
        VocalWorkbenchCommand::BatchTransaction { label, .. } => {
            if label.trim().is_empty() {
                "批量人声编辑".to_owned()
            } else {
                label.clone()
            }
        }
    }
}

fn apply_command_in_place(
    state: &mut VocalWorkbenchState,
    cmd: VocalWorkbenchCommand,
) -> Result<(), VocalWorkbenchError> {
    match cmd {
        VocalWorkbenchCommand::QuickSwipeSelect {
            group_id,
            take_lane_index,
            start_frame,
            end_frame,
            linked_all_tracks,
        } => {
            let group = state
                .groups
                .get_mut(&group_id)
                .ok_or(VocalWorkbenchError::GroupNotFound(group_id))?;
            apply_quick_swipe_select(
                group,
                take_lane_index,
                start_frame,
                end_frame,
                linked_all_tracks,
            )
        }
        VocalWorkbenchCommand::MoveSwipeBoundary {
            group_id,
            region_id,
            new_boundary_frame,
            is_right_edge,
        } => {
            let group = state
                .groups
                .get_mut(&group_id)
                .ok_or(VocalWorkbenchError::GroupNotFound(group_id))?;
            apply_move_swipe_boundary(group, region_id, new_boundary_frame, is_right_edge)
        }
        VocalWorkbenchCommand::SetAlignParams {
            group_id,
            track_id,
            time_tightness,
            pitch_tightness,
            formant_preserve,
        } => {
            let group = state
                .groups
                .get_mut(&group_id)
                .ok_or(VocalWorkbenchError::GroupNotFound(group_id))?;
            let track = group
                .align_tracks
                .get_mut(&track_id)
                .ok_or(VocalWorkbenchError::TrackNotFound { group_id, track_id })?;
            track.set_params(time_tightness, pitch_tightness, formant_preserve)
        }
        VocalWorkbenchCommand::SetSegmentGain {
            group_id,
            track_id,
            segment_id,
            gain_db,
            bypassed,
        } => {
            let group = state
                .groups
                .get_mut(&group_id)
                .ok_or(VocalWorkbenchError::GroupNotFound(group_id))?;
            let segments = group
                .clean_segments
                .get_mut(&track_id)
                .ok_or(VocalWorkbenchError::TrackNotFound { group_id, track_id })?;
            set_clean_segment_gain(segments, group_id, track_id, segment_id, gain_db, bypassed)
        }
        VocalWorkbenchCommand::SetAuditionMode { mode } => {
            state.audition_mode = mode;
            Ok(())
        }
        VocalWorkbenchCommand::BatchTransaction { commands, .. } => {
            if commands.is_empty() {
                return Err(VocalWorkbenchError::EmptyBatchTransaction);
            }
            for sub_cmd in commands {
                apply_command_in_place(state, sub_cmd)?;
            }
            Ok(())
        }
    }
}
