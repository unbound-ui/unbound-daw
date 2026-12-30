pub mod analog_vu_meter;
pub mod copy;
pub mod hysteresis_curve_panel;
pub mod reel_canvas;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_TAPE_TRANSPORT_DECK_CANVAS, KEY_TAPE_TRANSPORT_DECK_ROOT,
    build_tape_transport_deck_commands, build_tape_transport_deck_commands_with_stats,
    build_tape_transport_deck_view, handle_pointer_event,
};
pub use state::{
    ANALOG_VU_MAX_PRIMITIVES, AnalogVuBallistics, CHROME_MAX_PRIMITIVES,
    HYSTERESIS_CURVE_MAX_PRIMITIVES, PointerPhase, REEL_CANVAS_MAX_PRIMITIVES,
    TAPE_TRANSPORT_DECK_MAX_PRIMITIVES, TapeFormulaPhysicsVm, TapeFormulaVm, TapeSpeedIps,
    TapeTransportDeckAction, TapeTransportDeckLayout, TapeTransportDeckRenderStats,
    TapeTransportDeckState, TapeTransportMode, VU_REFERENCE_DBFS, apply_deck_action,
};
pub use theme_bridge::TapeDeckColors;
