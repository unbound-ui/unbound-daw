pub mod copy;
pub mod render;
pub mod rtpc_faders;
pub mod state;
pub mod state_matrix;
pub mod theme_bridge;
pub mod transition_matrix;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_RTPC_PANEL_CANVAS, KEY_RTPC_PANEL_ROOT, RtpcTransitionPanelView,
    build_rtpc_transition_panel_commands, build_rtpc_transition_panel_view,
};
pub use state::{
    ADAPTIVE_STUDIO_COMBINED_MAX_PRIMITIVES, Draw2dContext, Draw2dRect, MAX_VISIBLE_FADER_SLOTS,
    MAX_VISIBLE_RULE_ROWS, MAX_VISIBLE_STATE_CHIPS, MAX_VISIBLE_STINGERS, REGION_A_MAX_PRIMITIVES,
    REGION_B_MAX_PRIMITIVES, REGION_C_MAX_PRIMITIVES, RTPC_PANEL_UI_MAX_PRIMITIVES, RtpcFaderVm,
    RtpcPanelLayoutMetrics, RtpcPanelRenderStats, RtpcTransitionPanelAction,
    RtpcTransitionPanelState, StateSwitchButtonVm, StingerTriggerVm, TransitionRuleRowVm,
    apply_rtpc_panel_action,
};
pub use theme_bridge::{RtpcPanelColors, blend_rgba8};
