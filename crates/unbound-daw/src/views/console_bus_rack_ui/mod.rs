pub mod ab_compare_bar;
pub mod calibration_knobs;
pub mod copy;
pub mod group_link_rack;
pub mod state;
pub mod theme_bridge;
pub mod topology_selector;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::console_bus_rack_ui::ab_compare_bar::push_ab_compare_bar_commands;
use crate::views::console_bus_rack_ui::calibration_knobs::push_calibration_knobs_commands;
use crate::views::console_bus_rack_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::console_bus_rack_ui::group_link_rack::push_group_link_rack_commands;
use crate::views::console_bus_rack_ui::topology_selector::push_topology_selector_commands;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;
pub use state::{
    AB_COMPARE_BAR_MAX_PRIMITIVES, AbSnapshotSlot, CALIBRATION_KNOBS_MAX_PRIMITIVES,
    CONSOLE_BUS_RACK_MAX_PRIMITIVES, CalibrationKnobId, CalibrationSnapshotVm,
    ConsoleBusRackAction, ConsoleBusRackLayoutMetrics, ConsoleBusRackRenderStats,
    ConsoleBusRackState, ConsoleTopologyKind, Draw2dContext, Draw2dRect,
    GROUP_LINK_RACK_MAX_PRIMITIVES, GroupLinkSlotVm, MAX_GROUP_LINK_SLOTS,
    TAPE_CONSOLE_COMBINED_MAX_PRIMITIVES, TOPOLOGY_SELECTOR_MAX_PRIMITIVES, TapeFormulaTag,
    TapeSpeedSetting, apply_console_bus_rack_action,
};
pub use theme_bridge::ConsoleBusRackColors;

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

pub const KEY_CONSOLE_BUS_RACK_ROOT: u64 = canvas_key("daw_console_bus_rack_root");
pub const KEY_CONSOLE_BUS_RACK_CANVAS: u64 = canvas_key("daw_console_bus_rack_canvas");

pub struct ConsoleBusRackView;

impl ConsoleBusRackView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &ConsoleBusRackState,
    ) -> ConsoleBusRackRenderStats {
        let start_len = ctx.len();
        let layout = ConsoleBusRackLayoutMetrics::compute(rect);
        let colors = ConsoleBusRackColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: ConsoleBusRackColors::draw2d(colors.canvas_bg),
            stroke: ConsoleBusRackColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let ab_compare_bar_primitives =
            push_ab_compare_bar_commands(state, layout.ab_compare_bar_rect, &colors, ctx);
        let topology_selector_primitives =
            push_topology_selector_commands(state, layout.topology_selector_rect, &colors, ctx);
        let group_link_rack_primitives =
            push_group_link_rack_commands(state, layout.group_link_rack_rect, &colors, ctx);
        let calibration_knobs_primitives =
            push_calibration_knobs_commands(state, layout.calibration_knobs_rect, &colors, ctx);

        let total_primitives = ctx.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= CONSOLE_BUS_RACK_MAX_PRIMITIVES);

        ConsoleBusRackRenderStats {
            ab_compare_bar_primitives,
            topology_selector_primitives,
            group_link_rack_primitives,
            calibration_knobs_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn build_console_bus_rack_commands(
    state: &ConsoleBusRackState,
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
    let mut cmds = Vec::with_capacity(512);
    let _ = ConsoleBusRackView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_console_bus_rack_view(
    state: &ConsoleBusRackState,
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
    let colors = ConsoleBusRackColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let stats = ConsoleBusRackView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_CONSOLE_BUS_RACK_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_CONSOLE_BUS_RACK_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_CONSOLE_BUS_RACK_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_CONSOLE_BUS_RACK_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
