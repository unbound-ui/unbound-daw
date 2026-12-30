use crate::model::Project;

use super::batch_routing::{
    batch_add_or_update_send, batch_assign_output_bus, batch_remove_send,
    create_group_bus_and_route, toggle_clear_all_mute, toggle_clear_all_solo,
};
use super::link_groups::{
    apply_linked_fader_delta, apply_linked_mute, apply_linked_pan_delta, apply_linked_record_arm,
    apply_linked_send_delta, apply_linked_solo, begin_linked_fader_drag, create_link_group,
    delete_link_group, end_linked_fader_drag, reorder_channel_strip, reorder_channel_strips_batch,
    set_link_group_attributes, set_link_group_enabled, set_link_group_members,
};
use super::snapshots::{
    capture_snapshot, delete_snapshot, recall_snapshot, set_snapshot_ramp_ms, toggle_ab_snapshot,
};
use super::types::{
    MIX_ERGONOMICS_EXTENSION_KEY, MixErgonomicsCommand, MixErgonomicsError, MixErgonomicsHistory,
    MixErgonomicsOutcome, MixErgonomicsUndoRecord, ProjectMixErgonomicsState,
};

pub fn load_project_mix_ergonomics(
    project: &Project,
) -> Result<ProjectMixErgonomicsState, MixErgonomicsError> {
    match project.extra_fields.get(MIX_ERGONOMICS_EXTENSION_KEY) {
        Some(value) => {
            let mut state: ProjectMixErgonomicsState = serde_json::from_value(value.clone())?;
            state.sync_strip_order(project);
            Ok(state)
        }
        None => Ok(ProjectMixErgonomicsState::new_for_project(project)),
    }
}

pub fn store_project_mix_ergonomics(
    project: &mut Project,
    state: &ProjectMixErgonomicsState,
) -> Result<(), MixErgonomicsError> {
    let serialized = serde_json::to_value(state)?;
    project
        .extra_fields
        .insert(MIX_ERGONOMICS_EXTENSION_KEY.to_string(), serialized);
    Ok(())
}

fn command_label(command: &MixErgonomicsCommand) -> &'static str {
    match command {
        MixErgonomicsCommand::CreateLinkGroup { .. } => "create_link_group",
        MixErgonomicsCommand::DeleteLinkGroup { .. } => "delete_link_group",
        MixErgonomicsCommand::SetLinkGroupEnabled { .. } => "set_link_group_enabled",
        MixErgonomicsCommand::SetLinkGroupAttributes { .. } => "set_link_group_attributes",
        MixErgonomicsCommand::SetLinkGroupMembers { .. } => "set_link_group_members",
        MixErgonomicsCommand::SetClutchActive { .. } => "set_clutch_active",
        MixErgonomicsCommand::BeginLinkedFaderDrag { .. } => "begin_linked_fader_drag",
        MixErgonomicsCommand::ApplyLinkedFaderDelta { .. } => "apply_linked_fader_delta",
        MixErgonomicsCommand::EndLinkedFaderDrag => "end_linked_fader_drag",
        MixErgonomicsCommand::ApplyLinkedPanDelta { .. } => "apply_linked_pan_delta",
        MixErgonomicsCommand::ApplyLinkedMute { .. } => "apply_linked_mute",
        MixErgonomicsCommand::ApplyLinkedSolo { .. } => "apply_linked_solo",
        MixErgonomicsCommand::ApplyLinkedRecordArm { .. } => "apply_linked_record_arm",
        MixErgonomicsCommand::ApplyLinkedSendDelta { .. } => "apply_linked_send_delta",
        MixErgonomicsCommand::ReorderChannelStrip { .. } => "reorder_channel_strip",
        MixErgonomicsCommand::ReorderChannelStripsBatch { .. } => "reorder_channel_strips_batch",
        MixErgonomicsCommand::CaptureSnapshot { .. } => "capture_snapshot",
        MixErgonomicsCommand::DeleteSnapshot { .. } => "delete_snapshot",
        MixErgonomicsCommand::RecallSnapshot { .. } => "recall_snapshot",
        MixErgonomicsCommand::ToggleAbSnapshot => "toggle_ab_snapshot",
        MixErgonomicsCommand::SetLoudnessMatchEnabled { .. } => "set_loudness_match_enabled",
        MixErgonomicsCommand::SetSnapshotRampMs { .. } => "set_snapshot_ramp_ms",
        MixErgonomicsCommand::BatchAssignOutputBus { .. } => "batch_assign_output_bus",
        MixErgonomicsCommand::CreateGroupBusAndRoute { .. } => "create_group_bus_and_route",
        MixErgonomicsCommand::BatchAddOrUpdateSend { .. } => "batch_add_or_update_send",
        MixErgonomicsCommand::BatchRemoveSend { .. } => "batch_remove_send",
        MixErgonomicsCommand::ToggleClearAllSolo => "toggle_clear_all_solo",
        MixErgonomicsCommand::ToggleClearAllMute => "toggle_clear_all_mute",
    }
}

pub fn apply_mix_ergonomics_command(
    project: &mut Project,
    state: &mut ProjectMixErgonomicsState,
    command: MixErgonomicsCommand,
    history: Option<&mut MixErgonomicsHistory>,
) -> Result<MixErgonomicsOutcome, MixErgonomicsError> {
    let label = command_label(&command).to_string();
    let before_project = history.as_ref().map(|_| project.clone());
    let before_state = history.as_ref().map(|_| state.clone());

    let outcome = match command {
        MixErgonomicsCommand::CreateLinkGroup {
            name,
            color_index,
            temporary,
            attributes,
            members,
        } => create_link_group(
            project,
            state,
            name,
            color_index,
            temporary,
            attributes,
            members,
        )?,
        MixErgonomicsCommand::DeleteLinkGroup { group_id } => delete_link_group(state, group_id)?,
        MixErgonomicsCommand::SetLinkGroupEnabled { group_id, enabled } => {
            set_link_group_enabled(state, group_id, enabled)?
        }
        MixErgonomicsCommand::SetLinkGroupAttributes {
            group_id,
            attributes,
        } => set_link_group_attributes(state, group_id, attributes)?,
        MixErgonomicsCommand::SetLinkGroupMembers { group_id, members } => {
            set_link_group_members(project, state, group_id, members)?
        }
        MixErgonomicsCommand::SetClutchActive { active } => {
            state.clutch_active = active;
            MixErgonomicsOutcome::default()
        }
        MixErgonomicsCommand::BeginLinkedFaderDrag { anchor_track_id } => {
            begin_linked_fader_drag(project, state, anchor_track_id)?
        }
        MixErgonomicsCommand::ApplyLinkedFaderDelta {
            anchor_track_id,
            delta_db,
        } => apply_linked_fader_delta(project, state, anchor_track_id, delta_db)?,
        MixErgonomicsCommand::EndLinkedFaderDrag => end_linked_fader_drag(state),
        MixErgonomicsCommand::ApplyLinkedPanDelta {
            anchor_track_id,
            delta_pan,
        } => apply_linked_pan_delta(project, state, anchor_track_id, delta_pan)?,
        MixErgonomicsCommand::ApplyLinkedMute {
            anchor_track_id,
            mute,
        } => apply_linked_mute(project, state, anchor_track_id, mute)?,
        MixErgonomicsCommand::ApplyLinkedSolo {
            anchor_track_id,
            solo,
        } => apply_linked_solo(project, state, anchor_track_id, solo)?,
        MixErgonomicsCommand::ApplyLinkedRecordArm {
            anchor_track_id,
            armed,
        } => apply_linked_record_arm(project, state, anchor_track_id, armed)?,
        MixErgonomicsCommand::ApplyLinkedSendDelta {
            anchor_track_id,
            target_bus,
            delta_db,
        } => apply_linked_send_delta(project, state, anchor_track_id, target_bus, delta_db)?,
        MixErgonomicsCommand::ReorderChannelStrip {
            track_id,
            target_index,
        } => reorder_channel_strip(project, state, track_id, target_index)?,
        MixErgonomicsCommand::ReorderChannelStripsBatch {
            track_ids,
            target_index,
        } => reorder_channel_strips_batch(project, state, &track_ids, target_index)?,
        MixErgonomicsCommand::CaptureSnapshot {
            slot,
            label,
            reference_lufs,
        } => capture_snapshot(project, state, slot, label, reference_lufs)?,
        MixErgonomicsCommand::DeleteSnapshot { slot } => delete_snapshot(state, slot)?,
        MixErgonomicsCommand::RecallSnapshot { slot, scope } => {
            recall_snapshot(project, state, slot, scope)?
        }
        MixErgonomicsCommand::ToggleAbSnapshot => toggle_ab_snapshot(project, state)?,
        MixErgonomicsCommand::SetLoudnessMatchEnabled { enabled } => {
            state.loudness_match_enabled = enabled;
            if !enabled {
                state.last_compensation_db = 0.0;
            }
            MixErgonomicsOutcome::default()
        }
        MixErgonomicsCommand::SetSnapshotRampMs { ramp_ms } => {
            set_snapshot_ramp_ms(state, ramp_ms)?
        }
        MixErgonomicsCommand::BatchAssignOutputBus {
            track_ids,
            bus_ids,
            target,
        } => batch_assign_output_bus(project, &track_ids, &bus_ids, target)?,
        MixErgonomicsCommand::CreateGroupBusAndRoute { name, track_ids } => {
            create_group_bus_and_route(project, name, &track_ids)?
        }
        MixErgonomicsCommand::BatchAddOrUpdateSend {
            track_ids,
            target_bus,
            gain_db,
            tap,
        } => batch_add_or_update_send(project, &track_ids, target_bus, gain_db, tap)?,
        MixErgonomicsCommand::BatchRemoveSend {
            track_ids,
            target_bus,
        } => batch_remove_send(project, &track_ids, target_bus)?,
        MixErgonomicsCommand::ToggleClearAllSolo => toggle_clear_all_solo(project, state),
        MixErgonomicsCommand::ToggleClearAllMute => toggle_clear_all_mute(project, state),
    };

    if let (Some(hist), Some(before_proj), Some(before_st)) =
        (history, before_project, before_state)
    {
        hist.push(MixErgonomicsUndoRecord {
            label,
            before_project: before_proj,
            after_project: project.clone(),
            before_state: before_st,
            after_state: state.clone(),
        });
    }

    Ok(outcome)
}

pub fn undo_mix_ergonomics(
    project: &mut Project,
    state: &mut ProjectMixErgonomicsState,
    history: &mut MixErgonomicsHistory,
) -> bool {
    let Some(record) = history.pop_undo() else {
        return false;
    };
    *project = record.before_project;
    *state = record.before_state;
    true
}

pub fn redo_mix_ergonomics(
    project: &mut Project,
    state: &mut ProjectMixErgonomicsState,
    history: &mut MixErgonomicsHistory,
) -> bool {
    let Some(record) = history.pop_redo() else {
        return false;
    };
    *project = record.after_project;
    *state = record.after_state;
    true
}
