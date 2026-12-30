pub mod copy;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_MODULAR_MACRO_BROWSER_CANVAS, KEY_MODULAR_MACRO_BROWSER_ROOT, ModularMacroBrowserView,
    build_modular_macro_browser_commands, build_modular_macro_browser_view, hit_test_action,
};
pub use state::{
    BROWSER_PANEL_MAX_PRIMITIVES, CvModulationRoute, CvSignalDomain, DIFF_PANEL_MAX_PRIMITIVES,
    Draw2dContext, Draw2dRect, HEADER_BAR_MAX_PRIMITIVES, MACRO_COUNT, MACRO_PANEL_MAX_PRIMITIVES,
    MAX_VISIBLE_DIFF_ENTRIES, MAX_VISIBLE_MODULES, MAX_VISIBLE_ROUTES,
    MODULAR_MACRO_BROWSER_MAX_PRIMITIVES, MODULAR_PATCHBAY_BUDGET_PRIMITIVES,
    MODULAR_STUDIO_COMBINED_MAX_PRIMITIVES, MacroCurveMode, MacroSlotBinding,
    ModularMacroBrowserAction, ModularMacroBrowserLayoutMetrics, ModularMacroBrowserRenderStats,
    ModularMacroBrowserState, ModuleCatalogItem, ModuleCategory, PresetDiffEntry, PresetDiffKind,
    PresetDiffScope, PresetDiffSummary, PresetIntegrityStatus, ROUTING_PANEL_MAX_PRIMITIVES,
    apply_modular_macro_browser_action, compute_fnv1a_64,
};
pub use theme_bridge::ModularMacroBrowserColors;
