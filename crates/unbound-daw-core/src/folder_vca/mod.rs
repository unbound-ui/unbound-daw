pub mod eval;
pub mod ops;
pub mod types;
pub mod validate;

pub use eval::{
    collect_folder_descendant_tracks, compute_folder_summary_overview, db_to_linear,
    evaluate_all_tracks_vca_at_tick, evaluate_core_automation_lane, evaluate_curve_value,
    evaluate_effective_track_vca, evaluate_track_base_gain_db, evaluate_vca_automation_lane,
    evaluate_vca_group_gain_db, linear_to_db,
};
pub use ops::{
    FolderVcaCommand, FolderVcaHistory, FolderVcaUndoRecord, apply_folder_vca_command,
    load_project_folder_vca, redo_folder_vca_record, store_project_folder_vca,
    undo_folder_vca_record,
};
pub use types::{
    EffectiveTrackVcaState, FOLDER_VCA_EXTENSION_KEY, FolderMember, FolderSummaryClipKind,
    FolderSummaryOverview, FolderSummarySegment, FolderVcaError, MAX_FOLDER_COLOR_INDEX,
    MAX_VCA_COLOR_INDEX, MAX_VCA_GAIN_DB, MIN_VCA_GAIN_DB, ProjectFolderVcaState, TrackFolder,
    TrackFolderId, VcaAutomationLane, VcaAutomationPoint, VcaGroup, VcaGroupId,
};
pub use validate::{
    validate_folder_dag, validate_project_folder_vca, validate_vca_automation_lane,
};
