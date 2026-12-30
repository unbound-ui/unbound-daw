pub mod copy;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_MODULAR_PATCHBAY_CANVAS, KEY_MODULAR_PATCHBAY_ROOT, build_modular_patchbay_commands,
    build_modular_patchbay_commands_with_stats, build_modular_patchbay_view, handle_pointer_event,
};
pub use state::{
    CABLE_BEZIER_SEGMENTS, CableVisualState, KnobState, MODULAR_PATCHBAY_MAX_PRIMITIVES,
    ModularPatchbayIntent, ModularPatchbayLayout, ModularPatchbayRenderStats, ModularPatchbayState,
    ModuleKind, ModuleLayoutRect, ModulePanelState, PatchCableState, PointerPhase, PortDirection,
    PortSpec, PortTelemetry, RACK_ROW_COUNT, RACK_TOTAL_HP, ScopeTelemetry, SignalDomain,
    apply_intent, compute_cable_bezier_points, hit_test_cable, hit_test_module, hit_test_port,
};
pub use theme_bridge::{ModularPatchbayColors, SignalDomainColors};
