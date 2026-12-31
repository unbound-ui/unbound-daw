pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::comping_lane_hud_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::comping_lane_hud_ui::render::render_comping_lane_hud_with_stats;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;
pub use state::{
    COMPING_LANE_HUD_MAX_PRIMITIVES, CompSchemeVm, CompingHudLayoutMetrics, CompingHudRenderStats,
    CompingLaneHudAction, CompingLaneHudError, CompingLaneHudState, DEFAULT_SEAM_CROSSFADE_MS,
    DEFAULT_TIMELINE_TOTAL_TICKS, Draw2dContext, Draw2dRect, EditGroupLockMode, MAX_COMP_SCHEMES,
    MAX_HUD_UNDO_DEPTH, MAX_SEAM_CROSSFADE_MS, MAX_TAKE_LANES, MAX_VISIBLE_TAKE_LANES,
    MIN_SEAM_CROSSFADE_MS, PlaylistVersionBadgeVm, SeamCrossfadeSpec, SeamCurveKind, TakeLaneHudVm,
    TakeSliceSegmentVm, TimelineHudEditMode, apply_comping_hud_action,
};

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

pub const KEY_COMPING_LANE_HUD_ROOT: u64 = canvas_key("daw_comping_lane_hud_root");
pub const KEY_COMPING_LANE_HUD_CANVAS: u64 = canvas_key("daw_comping_lane_hud_canvas");

pub struct CompingLaneHudView;

impl CompingLaneHudView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        tokens: &StudioThemeTokens,
        state: &CompingLaneHudState,
    ) -> CompingHudRenderStats {
        render_comping_lane_hud_with_stats(ctx, rect, tokens, state)
    }
}

#[must_use]
pub fn build_comping_lane_hud_commands(
    state: &CompingLaneHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(420.0),
    );
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(256);
    let _ = CompingLaneHudView::render_with_stats(&mut cmds, rect, tokens, state);
    cmds
}

pub fn build_comping_lane_hud_view(
    state: &CompingLaneHudState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(420.0),
    );
    let tokens = StudioThemeTokens::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(256);
    let stats = CompingLaneHudView::render_with_stats(&mut cmds, rect, tokens, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(tokens.surface.canvas.to_rgba_array());

    view.container(KEY_COMPING_LANE_HUD_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_COMPING_LANE_HUD_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_COMPING_LANE_HUD_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_COMPING_LANE_HUD_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
