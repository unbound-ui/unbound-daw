pub mod copy;
pub mod graph_canvas;
pub mod render;
pub mod state;
pub mod theme_bridge;
pub mod transition_preview;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_ADAPTIVE_GRAPH_CANVAS, KEY_ADAPTIVE_GRAPH_ROOT, build_adaptive_music_graph_commands,
    build_adaptive_music_graph_commands_with_stats, build_adaptive_music_graph_view,
    handle_pointer_event,
};
pub use state::{
    ADAPTIVE_GRAPH_CANVAS_MAX_PRIMITIVES, ADAPTIVE_GRAPH_UI_MAX_PRIMITIVES,
    ADAPTIVE_TRANSITION_PREVIEW_MAX_PRIMITIVES, AdaptiveMusicGraphAction, AdaptiveMusicGraphLayout,
    AdaptiveMusicGraphRenderStats, AdaptiveMusicGraphUiState, MAX_VISIBLE_VERTICAL_LAYERS,
    SegmentNodeVm, TransitionEdgeVm, VerticalLayerMeterVm, apply_graph_action,
};
pub use theme_bridge::{AdaptiveGraphColors, blend_rgba8};
