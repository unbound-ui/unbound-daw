pub mod copy;
pub mod quota_bar;
pub mod renderer;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::pack_manager::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::pack_manager::quota_bar::build_quota_bar_commands;
use crate::views::pack_manager::renderer::{
    push_detail_commands, push_filter_commands, push_header_commands, push_list_commands,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;
pub use state::{
    Draw2dContext, Draw2dRect, MAX_VISIBLE_PACK_ROWS, PACK_MANAGER_MAX_PRIMITIVES,
    PACK_RECOVERY_COMBINED_MAX_PRIMITIVES, PackCategoryFilter, PackConflictChoice, PackListItemVm,
    PackManagerAction, PackManagerLayoutMetrics, PackManagerRenderStats, PackManagerViewState,
    PackTrustBadge, apply_pack_manager_action,
};
pub use theme_bridge::PackManagerColors;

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

pub const KEY_PACK_MANAGER_ROOT: u64 = canvas_key("daw_pack_manager_root");
pub const KEY_PACK_MANAGER_CANVAS: u64 = canvas_key("daw_pack_manager_canvas");

pub struct PackManagerView;

impl PackManagerView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &PackManagerViewState,
    ) -> PackManagerRenderStats {
        let start_len = ctx.len();
        let layout = PackManagerLayoutMetrics::compute(rect);
        let colors = PackManagerColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: PackManagerColors::draw2d(colors.canvas_bg),
            stroke: PackManagerColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let header_primitives = push_header_commands(state, layout.header_rect, &colors, ctx);
        let filter_primitives = push_filter_commands(state, layout.filter_rect, &colors, ctx);
        let list_primitives = push_list_commands(state, layout.list_rect, &colors, ctx);
        let detail_primitives = push_detail_commands(state, layout.detail_rect, &colors, ctx);
        let quota_primitives = build_quota_bar_commands(state, layout.quota_rect, &colors, ctx);

        let total_primitives = ctx.len() - start_len;
        debug_assert!(total_primitives <= PACK_MANAGER_MAX_PRIMITIVES);

        PackManagerRenderStats {
            header_primitives,
            filter_primitives,
            list_primitives,
            detail_primitives,
            quota_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn build_pack_manager_commands(
    state: &PackManagerViewState,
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
    let mut cmds = Vec::with_capacity(256);
    let _ = PackManagerView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_pack_manager_view(
    state: &PackManagerViewState,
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
    let colors = PackManagerColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(256);
    let stats = PackManagerView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_PACK_MANAGER_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_PACK_MANAGER_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_PACK_MANAGER_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_PACK_MANAGER_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
