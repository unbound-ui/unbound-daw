use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::Vec2;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::spectral_repair_canvas_ui::copy;
use crate::views::spectral_repair_canvas_ui::selection_tools::push_selection_and_stack_commands;
use crate::views::spectral_repair_canvas_ui::spectrogram_grid::push_spectrogram_grid_commands;
use crate::views::spectral_repair_canvas_ui::state::{
    SPECTRAL_REPAIR_CANVAS_MAX_PRIMITIVES, SpectralCanvasLayout, SpectralCanvasRenderStats,
    SpectralRepairCanvasState, sanitize_dim,
};
use crate::views::spectral_repair_canvas_ui::theme_bridge::SpectralRepairCanvasTheme;

const fn canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_SPECTRAL_REPAIR_CANVAS_ROOT: u64 = canvas_key("spectral_repair_canvas_root");
pub const KEY_SPECTRAL_REPAIR_CANVAS_SURFACE: u64 = canvas_key("spectral_repair_canvas_surface");

pub fn build_spectral_repair_canvas_commands_with_stats(
    state: &SpectralRepairCanvasState,
    width_px: f32,
    height_px: f32,
) -> (Vec<Draw2dCommand>, SpectralCanvasRenderStats) {
    let safe_w = sanitize_dim(width_px, 1280.0).max(320.0);
    let safe_h = sanitize_dim(height_px, 800.0).max(240.0);
    let theme = SpectralRepairCanvasTheme::from_theme_id(state.theme_id);
    let layout = SpectralCanvasLayout::compute(safe_w, safe_h);

    let mut cmds = Vec::with_capacity(1200);
    let (heatmap_primitives, grid_panel_primitives) =
        push_spectrogram_grid_commands(state, &theme, &layout, safe_w, safe_h, &mut cmds);
    let (overlay_primitives, ui_panel_primitives) =
        push_selection_and_stack_commands(state, &theme, &layout, safe_w, safe_h, &mut cmds);

    if cmds.len() > SPECTRAL_REPAIR_CANVAS_MAX_PRIMITIVES {
        cmds.truncate(SPECTRAL_REPAIR_CANVAS_MAX_PRIMITIVES);
    }

    let stats = SpectralCanvasRenderStats {
        total_primitives: cmds.len(),
        heatmap_primitives,
        overlay_primitives,
        panel_primitives: grid_panel_primitives + ui_panel_primitives,
    };

    (cmds, stats)
}

pub fn build_spectral_repair_canvas(
    state: &SpectralRepairCanvasState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> SpectralCanvasRenderStats {
    let safe_w = sanitize_dim(width_px, 1280.0).max(320.0);
    let safe_h = sanitize_dim(height_px, 800.0).max(240.0);
    let (cmds, stats) = build_spectral_repair_canvas_commands_with_stats(state, safe_w, safe_h);

    let theme = SpectralRepairCanvasTheme::from_theme_id(state.theme_id);
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(safe_w))
        .height(Dim::px(safe_h))
        .fill_rgba(theme.canvas_bg.to_rgba_array());

    view.container(KEY_SPECTRAL_REPAIR_CANVAS_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SPECTRAL_REPAIR_CANVAS_SURFACE,
            Some(Vec2::new(safe_w, safe_h)),
            cmds,
        );
        root.declare_semantic(
            KEY_SPECTRAL_REPAIR_CANVAS_ROOT,
            Role::Group,
            copy::TITLE_CANVAS,
        );
        root.declare_semantic(
            KEY_SPECTRAL_REPAIR_CANVAS_SURFACE,
            Role::Group,
            copy::SEMANTIC_ROOT_DESC,
        );
    });

    stats
}
