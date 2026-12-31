pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};

use crate::views::binaural_monitor_hud_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::studio_theme::ssot::StudioThemeTokens;

pub use copy::UI_COPY_CATALOG;
pub use render::render_binaural_monitor_hud_with_stats;
pub use state::{
    BINAURAL_HUD_HARD_CAP_PRIMITIVES, BINAURAL_HUD_MAX_PRIMITIVES, BinauralDistanceMode,
    BinauralMonitorHudAction, BinauralMonitorHudError, BinauralMonitorHudLayout,
    BinauralMonitorHudRenderStats, BinauralMonitorHudState, BinauralMonitorMode, ComplianceLevel,
    Draw2dContext, Draw2dRect, LoudnessComplianceState, MAX_ATMOS_TOTAL_CHANNELS,
    MAX_INTEGRATED_LOUDNESS_LKFS, MAX_SPEAKER_CHANNELS, MAX_TRUE_PEAK_DBTP, RT_BUDGET_RATIO_LIMIT,
    RT_DEGRADE_THRESHOLD_RATIO, ReflectionQualityTier, RtBudgetTierSpec, SPATIAL_RT_BUDGET_TIERS,
    StageTimingUs, UnifiedBedLayout,
};

const fn fnv1a_key(name: &str) -> u64 {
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

pub const KEY_BINAURAL_HUD_ROOT: u64 = fnv1a_key("daw_binaural_monitor_hud_root");
pub const KEY_BINAURAL_HUD_CANVAS: u64 = fnv1a_key("daw_binaural_monitor_hud_canvas");

pub struct BinauralMonitorHudView;

impl BinauralMonitorHudView {
    #[must_use]
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        state: &BinauralMonitorHudState,
    ) -> BinauralMonitorHudRenderStats {
        render_binaural_monitor_hud_with_stats(ctx, rect, state)
    }

    pub fn build_view(
        state: &BinauralMonitorHudState,
        viewport_size: Vec2,
        view: &mut ViewBuilder<'_>,
    ) -> BinauralMonitorHudRenderStats {
        let rect = Rect::new(
            0.0,
            0.0,
            viewport_size.x.max(480.0),
            viewport_size.y.max(360.0),
        );
        let theme = StudioThemeTokens::for_theme(state.theme_id);
        let mut cmds = Draw2dContext::with_capacity(256);
        let stats = Self::render_with_stats(&mut cmds, rect, state);

        let root_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(rect.size.x))
            .height(Dim::px(rect.size.y))
            .fill_rgba(theme.surface.canvas.to_rgba_array());

        view.container(KEY_BINAURAL_HUD_ROOT, root_desc, |root| {
            root.canvas_draw_list(
                KEY_BINAURAL_HUD_CANVAS,
                Some(Vec2::new(rect.size.x, rect.size.y)),
                cmds,
            );
            root.declare_semantic(KEY_BINAURAL_HUD_ROOT, Role::Group, COPY_ACC_ROOT);
            root.declare_semantic(KEY_BINAURAL_HUD_CANVAS, Role::Group, COPY_ACC_CANVAS);
        });

        stats
    }
}
