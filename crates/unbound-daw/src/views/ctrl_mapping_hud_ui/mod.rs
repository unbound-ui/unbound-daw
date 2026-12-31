pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{CtrlMappingHudError, UI_COPY_CATALOG};
pub use render::{
    KEY_CTRL_MAPPING_HUD_CANVAS, KEY_CTRL_MAPPING_HUD_ROOT, build_ctrl_mapping_hud_commands,
    build_ctrl_mapping_hud_commands_with_stats, build_ctrl_mapping_hud_view, handle_pointer_event,
};
pub use state::{
    AutomationMode, CTRL_MAPPING_BANK_SIZE, CTRL_MAPPING_HUD_MAX_PRIMITIVES,
    CTRL_MAPPING_MACRO_SLOTS, CTRL_MAPPING_MAX_CHANNELS, ChannelMappingEntry, CtrlMappingHudAction,
    CtrlMappingHudLayout, CtrlMappingHudRenderStats, CtrlMappingHudState, CtrlMappingTelemetry,
    CurveShapeKind, FeedbackStatus, LearnPhase, MacroSlotEntry, MappingSourceKind, PointerPhase,
    TakeoverMode, apply_hud_action, detect_mapping_conflicts, evaluate_curve, evaluate_macro_range,
    sanitize_norm,
};
