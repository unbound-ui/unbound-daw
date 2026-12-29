pub mod state;
pub mod view;

pub use state::{
    FolderVcaViewAction, FolderVcaViewController, FolderVcaViewError, FolderVcaViewState,
    apply_folder_vca_action,
};
pub use view::{
    FolderTreeRow, FolderTreeRowKind, FolderVcaHarnessApp, FolderVcaPanelProps,
    GhostFaderIndicator, KEY_FOLDER_TREE_CARD, KEY_FOLDER_VCA_ROOT, KEY_VCA_STRIP_CARD,
    build_folder_summary_draw_commands, build_folder_vca_workspace_panel,
    build_ghost_fader_draw_commands, build_visible_folder_tree_rows, compute_vca_ghost_faders,
};
