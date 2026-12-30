pub mod batch_routing;
pub mod link_groups;
pub mod ops;
pub mod snapshots;
pub mod types;

#[cfg(test)]
mod tests;

pub use batch_routing::{
    batch_add_or_update_send, batch_assign_output_bus, batch_remove_send,
    create_group_bus_and_route, toggle_clear_all_mute, toggle_clear_all_solo,
    would_create_bus_cycle,
};
pub use link_groups::{
    apply_linked_fader_delta, apply_linked_mute, apply_linked_pan_delta, apply_linked_record_arm,
    apply_linked_send_delta, apply_linked_solo, begin_linked_fader_drag, create_link_group,
    delete_link_group, end_linked_fader_drag, reorder_channel_strip, reorder_channel_strips_batch,
    set_link_group_attributes, set_link_group_enabled, set_link_group_members,
};
pub use ops::{
    apply_mix_ergonomics_command, load_project_mix_ergonomics, redo_mix_ergonomics,
    store_project_mix_ergonomics, undo_mix_ergonomics,
};
pub use snapshots::{
    capture_snapshot, compute_click_free_ramp, compute_loudness_compensation_db, delete_snapshot,
    recall_snapshot, set_snapshot_ramp_ms, toggle_ab_snapshot,
};
pub use types::{
    BusMixSnapshot, DEFAULT_QUICK_SNAPSHOT_SLOTS, DEFAULT_SNAPSHOT_RAMP_MS, FaderDragAnchor,
    LINK_GROUP_COLOR_COUNT, LinkAttributes, LinkGroupId, MAX_LINK_GROUPS,
    MAX_LOUDNESS_COMPENSATION_DB, MAX_MIX_SNAPSHOTS, MAX_SNAPSHOT_RAMP_MS, MIN_SNAPSHOT_RAMP_MS,
    MIX_ERGONOMICS_EXTENSION_KEY, MixErgonomicsCommand, MixErgonomicsError, MixErgonomicsHistory,
    MixErgonomicsOutcome, MixErgonomicsUndoRecord, MixLinkGroup, MixSnapshot, PanLinkMode,
    ProjectMixErgonomicsState, RecallScope, SendSnapshotState, SoloMuteClearMemory,
    TRACK_FX_BYPASS_EXTENSION_KEY, TrackMixSnapshot, TrackTransitionPlan, TransitionRampSample,
    clamp_gain_db, clamp_pan,
};
