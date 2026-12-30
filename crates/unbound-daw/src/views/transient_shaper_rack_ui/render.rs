use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::transient_shaper_rack_ui::sidechain_ab_bar::push_sidechain_and_ab_bar_commands;
use crate::views::transient_shaper_rack_ui::state::{
    Draw2dContext, Draw2dRect, TRANSIENT_SHAPER_RACK_MAX_PRIMITIVES, TransientShaperRackLayout,
    TransientShaperRackRenderStats, TransientShaperRackUiState,
};
use crate::views::transient_shaper_rack_ui::theme_bridge::TransientShaperRackColors;
use crate::views::transient_shaper_rack_ui::transient_bands_rack::push_transient_bands_rack_commands;

pub struct TransientShaperRackView;

impl TransientShaperRackView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &TransientShaperRackUiState,
    ) -> TransientShaperRackRenderStats {
        let start_len = ctx.len();
        let layout = TransientShaperRackLayout::compute(rect);
        let colors = TransientShaperRackColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: TransientShaperRackColors::draw2d(colors.canvas_bg),
            stroke: TransientShaperRackColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let band_rack_primitives =
            push_transient_bands_rack_commands(state, layout.band_rack_rect, &colors, ctx);
        let control_bar_primitives = push_sidechain_and_ab_bar_commands(
            state,
            layout.top_bar_rect,
            layout.listen_bar_rect,
            layout.suggestions_rect,
            &colors,
            ctx,
        );

        let total_primitives = ctx.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= TRANSIENT_SHAPER_RACK_MAX_PRIMITIVES);

        TransientShaperRackRenderStats {
            total_primitives,
            band_rack_primitives,
            control_bar_primitives,
        }
    }
}

#[must_use]
pub fn build_transient_shaper_rack_commands(
    state: &TransientShaperRackUiState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(460.0),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(512);
    let _ = TransientShaperRackView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}
