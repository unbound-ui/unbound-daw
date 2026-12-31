pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Vec2;

pub use crate::views::bus_matrix_routing_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_FOOTER, COPY_ACC_HEADER, COPY_ACC_ROOT, COPY_FOOTER_HINT,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_STATUS_BUDGET_TRUNCATED, UI_COPY_CATALOG,
};
pub use crate::views::bus_matrix_routing_ui::render::{
    MatrixHitRegions, build_bus_matrix_draw_commands, hit_test_bus_matrix,
};
pub use crate::views::bus_matrix_routing_ui::state::{
    BUS_MATRIX_MAX_PRIMITIVES, BusMatrixFilterKind, BusMatrixRenderStats, BusMatrixRoutingUiState,
    BusMatrixTapFilter, BusMatrixUiAction, DEFAULT_GAIN_STEP_DB, DEFAULT_PAN_STEP,
    DEFAULT_SAMPLE_RATE_HZ, MatrixCellCoord, default_demo_graph,
};

const fn panel_key(name: &str) -> u64 {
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

pub const KEY_BUS_MATRIX_ROOT: u64 = panel_key("daw_bus_matrix_routing_root");
pub const KEY_BUS_MATRIX_HEADER: u64 = panel_key("daw_bus_matrix_routing_header");
pub const KEY_BUS_MATRIX_CANVAS: u64 = panel_key("daw_bus_matrix_routing_canvas");
pub const KEY_BUS_MATRIX_FOOTER: u64 = panel_key("daw_bus_matrix_routing_footer");

pub fn count_bus_matrix_primitives(
    state: &BusMatrixRoutingUiState,
    width_px: f32,
    height_px: f32,
) -> usize {
    let (_commands, _regions, stats) = build_bus_matrix_draw_commands(state, width_px, height_px);
    stats.primitive_count
}

pub fn build_bus_matrix_routing_view(
    state: &BusMatrixRoutingUiState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) {
    let safe_w = width_px.max(640.0);
    let safe_h = height_px.max(360.0);
    let canvas_h = (safe_h - 92.0).max(260.0);
    let (commands, _regions, stats) = build_bus_matrix_draw_commands(state, safe_w, canvas_h);
    let footer_text = if stats.truncated_for_budget {
        COPY_STATUS_BUDGET_TRUNCATED
    } else {
        COPY_FOOTER_HINT
    };

    view.container(
        KEY_BUS_MATRIX_ROOT,
        RawNodeDesc::container()
            .column()
            .width(Dim::px(safe_w))
            .height(Dim::px(safe_h))
            .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
            .gap(6.0),
        |root| {
            root.declare_semantic(KEY_BUS_MATRIX_ROOT, Role::Group, COPY_ACC_ROOT);
            root.container(
                KEY_BUS_MATRIX_HEADER,
                RawNodeDesc::container()
                    .row()
                    .width(Dim::px(safe_w - 20.0))
                    .height(Dim::px(30.0))
                    .gap(8.0),
                |header| {
                    header.declare_semantic(KEY_BUS_MATRIX_HEADER, Role::Group, COPY_ACC_HEADER);
                    header.text(
                        panel_key("daw_bus_matrix_title"),
                        COPY_PANEL_TITLE,
                        TextStyle::sized(15.0),
                    );
                    header.text(
                        panel_key("daw_bus_matrix_subtitle"),
                        COPY_PANEL_SUBTITLE,
                        TextStyle::sized(11.5),
                    );
                    header.badge(
                        panel_key("daw_bus_matrix_layer_badge"),
                        BadgeDesc::label(state.theme_id.display_name()),
                    );
                },
            );
            root.canvas_draw_list(
                KEY_BUS_MATRIX_CANVAS,
                Some(Vec2::new(safe_w - 20.0, canvas_h)),
                commands,
            );
            root.declare_semantic(KEY_BUS_MATRIX_CANVAS, Role::Group, COPY_ACC_CANVAS);
            root.container(
                KEY_BUS_MATRIX_FOOTER,
                RawNodeDesc::container()
                    .row()
                    .width(Dim::px(safe_w - 20.0))
                    .height(Dim::px(24.0))
                    .gap(8.0),
                |footer| {
                    footer.declare_semantic(KEY_BUS_MATRIX_FOOTER, Role::Group, COPY_ACC_FOOTER);
                    footer.text(
                        panel_key("daw_bus_matrix_footer_hint"),
                        footer_text,
                        TextStyle::sized(11.0),
                    );
                },
            );
        },
    );
}
