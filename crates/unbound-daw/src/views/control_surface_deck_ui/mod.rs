pub mod copy;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_CONTROL_SURFACE_DECK_CANVAS, KEY_CONTROL_SURFACE_DECK_ROOT,
    build_control_surface_deck_commands, build_control_surface_deck_commands_with_stats,
    build_control_surface_deck_view, handle_pointer_event,
};
pub use state::{
    CONTROL_SURFACE_BANK_SIZE, CONTROL_SURFACE_DECK_MAX_PRIMITIVES, CONTROL_SURFACE_MAX_TRACKS,
    ChannelStripState, ControlSurfaceDeckAction, ControlSurfaceDeckLayout,
    ControlSurfaceDeckRenderStats, ControlSurfaceDeckState, LedState, MasterStripState,
    PointerPhase, StripLedKind, TakeoverHint, TimecodeDisplay, TransportButtonKind, TransportState,
    VPotLedMode, apply_deck_action,
};
pub use theme_bridge::{ControlSurfaceColors, TrackSwatchColors};
