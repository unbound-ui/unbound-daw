pub mod copy;
pub mod renderer;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::redundancy_watchdog_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::redundancy_watchdog_ui::renderer::{
    push_events_commands, push_footer_commands, push_header_commands, push_heartbeat_commands,
    push_nodes_commands,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;
pub use state::{
    Draw2dContext, Draw2dRect, FailoverEventSeverity, FailoverEventVm, FailoverPolicyMode,
    HeartbeatSampleVm, MAX_FAILOVER_EVENTS, MAX_HEARTBEAT_HISTORY, MAX_VISIBLE_EVENTS,
    MAX_WATCHDOG_NODES, RedundancyWatchdogAction, RedundancyWatchdogState,
    WATCHDOG_MAX_FRAME_PRIMITIVES, WatchdogLayoutMetrics, WatchdogNodeHealth, WatchdogNodeRole,
    WatchdogNodeVm, WatchdogRenderStats, apply_watchdog_action, sanitize_non_negative_f32,
};
pub use theme_bridge::WatchdogColors;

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

pub const KEY_WATCHDOG_ROOT: u64 = canvas_key("daw_redundancy_watchdog_root");
pub const KEY_WATCHDOG_CANVAS: u64 = canvas_key("daw_redundancy_watchdog_canvas");

pub struct RedundancyWatchdogView;

impl RedundancyWatchdogView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &RedundancyWatchdogState,
    ) -> WatchdogRenderStats {
        let start_len = ctx.len();
        let layout = WatchdogLayoutMetrics::compute(rect, state.compact);
        let colors = WatchdogColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: WatchdogColors::draw2d(colors.canvas_bg),
            stroke: WatchdogColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let header_primitives = push_header_commands(state, layout.header_rect, &colors, ctx);
        let nodes_primitives = push_nodes_commands(state, layout.nodes_rect, &colors, ctx);
        let heartbeat_primitives =
            push_heartbeat_commands(state, layout.heartbeat_rect, &colors, ctx);
        let events_primitives = push_events_commands(state, layout.events_rect, &colors, ctx);
        let footer_primitives = push_footer_commands(state, layout.footer_rect, &colors, ctx);

        let total_primitives = ctx.len() - start_len;
        debug_assert!(total_primitives <= WATCHDOG_MAX_FRAME_PRIMITIVES);

        WatchdogRenderStats {
            header_primitives,
            nodes_primitives,
            heartbeat_primitives,
            events_primitives,
            footer_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn build_redundancy_watchdog_commands(
    state: &RedundancyWatchdogState,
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
    let _ = RedundancyWatchdogView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_redundancy_watchdog_view(
    state: &RedundancyWatchdogState,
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
    let colors = WatchdogColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(256);
    let stats = RedundancyWatchdogView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_WATCHDOG_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_WATCHDOG_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_WATCHDOG_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_WATCHDOG_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
