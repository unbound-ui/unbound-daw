pub mod copy;
pub mod layout;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::headphone_profile_hud_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::headphone_profile_hud_ui::layout::HeadphoneHudLayout;
use crate::views::headphone_profile_hud_ui::render::{
    push_band_table_commands, push_curve_commands, push_footer_commands, push_header_commands,
    push_meter_commands,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;
pub use state::{
    CURVE_SAMPLE_COUNT, Draw2dContext, Draw2dRect, HeadphoneEqBandRow, HeadphoneFilterKind,
    HeadphoneHudAction, HeadphoneHudRenderStats, HeadphoneProfileHudState, HeadphoneProfileOption,
    HeadphoneTargetCurveKind, HeadroomSeverity, MAX_HEADPHONE_EQ_BANDS,
    MAX_HEADPHONE_HUD_PRIMITIVES, MAX_HEADPHONE_PROFILES, apply_headphone_hud_action,
};
pub use theme_bridge::HeadphoneHudColors;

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

pub const KEY_HEADPHONE_HUD_ROOT: u64 = canvas_key("daw_headphone_profile_hud_root");
pub const KEY_HEADPHONE_HUD_CANVAS: u64 = canvas_key("daw_headphone_profile_hud_canvas");

pub struct HeadphoneProfileHudView;

impl HeadphoneProfileHudView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &HeadphoneProfileHudState,
    ) -> HeadphoneHudRenderStats {
        let start_len = ctx.len();
        let layout = HeadphoneHudLayout::compute(rect);
        let colors = HeadphoneHudColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: HeadphoneHudColors::draw2d(colors.canvas_bg),
            stroke: HeadphoneHudColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let header_primitives = push_header_commands(state, layout.header_rect, &colors, ctx);
        let curve_primitives = push_curve_commands(state, &layout, &colors, ctx);
        let meter_primitives = push_meter_commands(state, layout.meter_rect, &colors, ctx);
        let band_table_primitives = push_band_table_commands(state, &layout, &colors, ctx);
        let footer_primitives = push_footer_commands(state, layout.footer_rect, &colors, ctx);

        let total_primitives = ctx.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= MAX_HEADPHONE_HUD_PRIMITIVES);

        HeadphoneHudRenderStats {
            header_primitives,
            curve_primitives,
            meter_primitives,
            band_table_primitives,
            footer_primitives,
            total_primitives,
            budget_primitives: MAX_HEADPHONE_HUD_PRIMITIVES,
        }
    }
}

#[must_use]
pub fn build_headphone_profile_hud_commands(
    state: &HeadphoneProfileHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(480.0),
        viewport_size.y.max(420.0),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(256);
    let _ = HeadphoneProfileHudView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_headphone_profile_hud_view(
    state: &HeadphoneProfileHudState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(480.0),
        viewport_size.y.max(420.0),
    );
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let colors = HeadphoneHudColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(256);
    let stats = HeadphoneProfileHudView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_HEADPHONE_HUD_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_HEADPHONE_HUD_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_HEADPHONE_HUD_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_HEADPHONE_HUD_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
