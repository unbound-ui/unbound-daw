pub mod copy;
pub mod panels;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::scale_viewport_hud_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::scale_viewport_hud_ui::panels::{
    push_header_commands, push_kpi_cards_commands, push_lod_panel_commands,
    push_track_matrix_commands, push_watermark_bar_commands,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;
pub use state::{
    Draw2dContext, Draw2dRect, MAX_MONITORED_TRACKS, MemoryPressureLevel, SCALE_HUD_MAX_PRIMITIVES,
    ScaleHudAction, ScaleHudLayoutMetrics, ScaleHudRenderStats, ScaleHudState, TrackStreamStatus,
    TrackStreamTileVm, WaveformTierStatus, apply_scale_hud_action,
};
pub use theme_bridge::ScaleHudColors;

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

pub const KEY_SCALE_HUD_ROOT: u64 = canvas_key("daw_scale_viewport_hud_root");
pub const KEY_SCALE_HUD_CANVAS: u64 = canvas_key("daw_scale_viewport_hud_canvas");

pub struct ScaleViewportHudView;

impl ScaleViewportHudView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &ScaleHudState,
    ) -> ScaleHudRenderStats {
        let start_len = ctx.len();
        let layout = ScaleHudLayoutMetrics::compute(rect);
        let colors = ScaleHudColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: ScaleHudColors::draw2d(colors.canvas_bg),
            stroke: ScaleHudColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let header_primitives = push_header_commands(state, layout.header_rect, &colors, ctx);
        let kpi_primitives = push_kpi_cards_commands(state, layout.kpi_rect, &colors, ctx);
        let watermark_primitives =
            push_watermark_bar_commands(state, layout.watermark_rect, &colors, ctx);
        let lod_primitives = push_lod_panel_commands(state, layout.lod_rect, &colors, ctx);
        let matrix_primitives = push_track_matrix_commands(state, layout.matrix_rect, &colors, ctx);

        let total_primitives = ctx.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= SCALE_HUD_MAX_PRIMITIVES);

        ScaleHudRenderStats {
            header_primitives,
            kpi_primitives,
            watermark_primitives,
            lod_primitives,
            matrix_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn build_scale_viewport_hud_commands(
    state: &ScaleHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(384);
    let _ = ScaleViewportHudView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_scale_viewport_hud_view(
    state: &ScaleHudState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let colors = ScaleHudColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(384);
    let stats = ScaleViewportHudView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_SCALE_HUD_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SCALE_HUD_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_SCALE_HUD_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_SCALE_HUD_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
