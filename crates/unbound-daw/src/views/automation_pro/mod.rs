pub mod canvas;
pub mod copy;
pub mod state;
pub mod types;
pub mod view;

pub use canvas::build_automation_pro_canvas_commands;
pub use copy::UI_COPY_CATALOG;
pub use state::{AutomationProWorkbenchState, apply_automation_pro_action, default_demo_sublanes};
pub use types::{
    AutomationDrawTool, AutomationProAction, AutomationProNavKey, AutomationProViewportMetrics,
    KEY_AUTO_PRO_CANCEL_PREVIEW_BTN, KEY_AUTO_PRO_CANVAS, KEY_AUTO_PRO_COMMIT_PREVIEW_BTN,
    KEY_AUTO_PRO_FOLLOW_CLIP_BTN, KEY_AUTO_PRO_RESET_DEPTH_BTN, KEY_AUTO_PRO_RESET_TOL_BTN,
    KEY_AUTO_PRO_ROOT, KEY_AUTO_PRO_STACK_TOGGLE_BTN, KEY_AUTO_PRO_STAMP_APPLY_BTN,
    KEY_AUTO_PRO_STAMP_BAR, KEY_AUTO_PRO_SUBLANE_LIST, KEY_AUTO_PRO_TOOLBAR,
    KEY_AUTO_PRO_TOOLTIP_OVERLAY, KEY_AUTO_PRO_TRANSFORM_BAR,
};
pub use view::{
    build_automation_pro_workbench, division_label, rhythm_label, tool_label, waveform_label,
};
