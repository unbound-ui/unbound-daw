use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::param_bridge_matrix_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BADGE_BYPASSED, COPY_BADGE_CLAMPED, COPY_BADGE_CONFLICT,
    COPY_BADGE_LOCKED, COPY_BADGE_NORMAL, COPY_BTN_BYPASS, COPY_BTN_ENABLE, COPY_BTN_LOCK,
    COPY_BTN_UNLOCK, COPY_COL_ACTIONS, COPY_COL_CURVE, COPY_COL_PHYSICAL, COPY_COL_SOURCE,
    COPY_COL_STATUS, COPY_COL_TARGET, COPY_COL_VALUE, COPY_CURVE_AXIS_INPUT,
    COPY_CURVE_AXIS_OUTPUT, COPY_CURVE_PANEL_TITLE, COPY_EMPTY_CONFLICTS, COPY_EMPTY_ROWS,
    COPY_FILTER_CONFLICTS_OFF, COPY_FILTER_CONFLICTS_ON, COPY_WORKBENCH_SUBTITLE,
    COPY_WORKBENCH_TITLE, format_clamped_count_zh, format_row_summary_zh,
    format_selected_binding_zh,
};
use crate::views::param_bridge_matrix_ui::state::{
    BridgeMatrixRowModel, PARAM_BRIDGE_MATRIX_PRIMITIVE_BUDGET, ParamBridgeMatrixLayout,
    ParamBridgeMatrixThemeColors, ParamBridgeMatrixUiState, clamp_curve_points, count_clamped,
    count_conflicts, visible_rows,
};
use crate::views::studio_theme::ssot::DawThemeId;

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

pub const KEY_PARAM_BRIDGE_MATRIX_ROOT: u64 = canvas_key("daw_param_bridge_matrix_root");
pub const KEY_PARAM_BRIDGE_MATRIX_CANVAS: u64 = canvas_key("daw_param_bridge_matrix_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParamBridgeMatrixRenderStats {
    pub header_primitives: usize,
    pub curve_primitives: usize,
    pub table_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}

#[must_use]
pub fn build_param_bridge_matrix_commands_with_stats(
    state: &ParamBridgeMatrixUiState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, ParamBridgeMatrixRenderStats) {
    let layout = ParamBridgeMatrixLayout::compute(state, viewport_size);
    let colors = ParamBridgeMatrixThemeColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(512);

    let header_start = cmds.len();
    push_header(&mut cmds, state, &layout, &colors);
    let header_primitives = cmds.len().saturating_sub(header_start);

    let curve_start = cmds.len();
    push_curve_panel(&mut cmds, state, &layout, &colors);
    let curve_primitives = cmds.len().saturating_sub(curve_start);

    let table_start = cmds.len();
    push_table_panel(&mut cmds, state, &layout, &colors);
    let table_primitives = cmds.len().saturating_sub(table_start);

    let footer_start = cmds.len();
    push_footer(&mut cmds, state, &layout, &colors);
    let footer_primitives = cmds.len().saturating_sub(footer_start);

    cmds.truncate(PARAM_BRIDGE_MATRIX_PRIMITIVE_BUDGET);
    let total_primitives = cmds.len();

    (
        cmds,
        ParamBridgeMatrixRenderStats {
            header_primitives,
            curve_primitives,
            table_primitives,
            footer_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_param_bridge_matrix_commands(
    state: &ParamBridgeMatrixUiState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_param_bridge_matrix_commands_with_stats(state, viewport_size, theme_id).0
}

#[must_use]
pub fn build_bridge_matrix_layout_metrics(
    state: &ParamBridgeMatrixUiState,
    viewport_width: f32,
    viewport_height: f32,
) -> usize {
    let (_, stats) = build_param_bridge_matrix_commands_with_stats(
        state,
        Vec2::new(viewport_width, viewport_height),
        DawThemeId::Dark,
    );
    stats.total_primitives
}

pub fn build_param_bridge_matrix_view(
    state: &ParamBridgeMatrixUiState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = ParamBridgeMatrixLayout::compute(state, viewport_size);
    let colors = ParamBridgeMatrixThemeColors::for_theme(theme_id);
    let (cmds, stats) =
        build_param_bridge_matrix_commands_with_stats(state, viewport_size, theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_PARAM_BRIDGE_MATRIX_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_PARAM_BRIDGE_MATRIX_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_PARAM_BRIDGE_MATRIX_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_PARAM_BRIDGE_MATRIX_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ParamBridgeMatrixUiState,
    layout: &ParamBridgeMatrixLayout,
    colors: &ParamBridgeMatrixThemeColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: ParamBridgeMatrixThemeColors::draw2d(colors.canvas_bg),
        stroke: ParamBridgeMatrixThemeColors::none(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [6.0; 4],
        fill: ParamBridgeMatrixThemeColors::draw2d(colors.panel_bg),
        stroke: ParamBridgeMatrixThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 6.0,
            260.0,
            18.0,
        ),
        COPY_WORKBENCH_TITLE,
        13.0,
        ParamBridgeMatrixThemeColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 24.0,
            (layout.header_rect.size.x - 160.0).max(120.0),
            14.0,
        ),
        COPY_WORKBENCH_SUBTITLE,
        9.5,
        ParamBridgeMatrixThemeColors::draw2d(colors.text_secondary),
    ));

    let filter_fill = if state.show_conflicts_only {
        colors.status_warning_soft
    } else {
        colors.card_bg
    };
    let filter_stroke = if state.show_conflicts_only {
        colors.status_warning
    } else {
        colors.control_border
    };
    let filter_label = if state.show_conflicts_only {
        COPY_FILTER_CONFLICTS_ON
    } else {
        COPY_FILTER_CONFLICTS_OFF
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.filter_btn_rect,
        radii: [5.0; 4],
        fill: ParamBridgeMatrixThemeColors::draw2d(filter_fill),
        stroke: ParamBridgeMatrixThemeColors::draw2d(filter_stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.filter_btn_rect.origin.x + 8.0,
            layout.filter_btn_rect.origin.y + 7.0,
            (layout.filter_btn_rect.size.x - 16.0).max(20.0),
            14.0,
        ),
        filter_label,
        9.5,
        ParamBridgeMatrixThemeColors::draw2d(colors.text_primary),
    ));
}

fn push_curve_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ParamBridgeMatrixUiState,
    layout: &ParamBridgeMatrixLayout,
    colors: &ParamBridgeMatrixThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.curve_card_rect,
        radii: [6.0; 4],
        fill: ParamBridgeMatrixThemeColors::draw2d(colors.card_bg),
        stroke: ParamBridgeMatrixThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.curve_card_rect.origin.x + 12.0,
            layout.curve_card_rect.origin.y + 7.0,
            180.0,
            16.0,
        ),
        COPY_CURVE_PANEL_TITLE,
        11.0,
        ParamBridgeMatrixThemeColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.curve_card_rect.origin.x + layout.curve_card_rect.size.x - 180.0,
            layout.curve_card_rect.origin.y + 7.0,
            168.0,
            16.0,
        ),
        format_selected_binding_zh(state.selected_binding),
        9.5,
        ParamBridgeMatrixThemeColors::draw2d(colors.text_secondary),
    ));

    let plot = layout.curve_plot_rect;
    cmds.push(Draw2dCommand::Rect {
        rect: plot,
        fill: ParamBridgeMatrixThemeColors::draw2d(colors.panel_bg),
        stroke: ParamBridgeMatrixThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in 1..4 {
        let t = step as f32 * 0.25;
        let gx = plot.origin.x + plot.size.x * t;
        let gy = plot.origin.y + plot.size.y * t;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, plot.origin.y),
            end: Vec2::new(gx, plot.origin.y + plot.size.y),
            color: ParamBridgeMatrixThemeColors::draw2d(colors.curve_grid),
            width: 1.0,
            opacity: 0.65,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x, gy),
            end: Vec2::new(plot.origin.x + plot.size.x, gy),
            color: ParamBridgeMatrixThemeColors::draw2d(colors.curve_grid),
            width: 1.0,
            opacity: 0.65,
        });
    }

    let points = clamp_curve_points(&state.curve_preview_points);
    let denom = (points.len() - 1) as f32;
    for pair_idx in 0..(points.len() - 1) {
        let x0 = plot.origin.x + plot.size.x * (pair_idx as f32 / denom);
        let y0 = plot.origin.y + plot.size.y * (1.0 - points[pair_idx]);
        let x1 = plot.origin.x + plot.size.x * ((pair_idx + 1) as f32 / denom);
        let y1 = plot.origin.y + plot.size.y * (1.0 - points[pair_idx + 1]);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, y0),
            end: Vec2::new(x1, y1),
            color: ParamBridgeMatrixThemeColors::draw2d(colors.curve_stroke),
            width: 2.0,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x,
            plot.origin.y + plot.size.y + 3.0,
            120.0,
            12.0,
        ),
        COPY_CURVE_AXIS_INPUT,
        8.5,
        ParamBridgeMatrixThemeColors::draw2d(colors.text_disabled),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x - 90.0,
            plot.origin.y + plot.size.y + 3.0,
            90.0,
            12.0,
        ),
        COPY_CURVE_AXIS_OUTPUT,
        8.5,
        ParamBridgeMatrixThemeColors::draw2d(colors.text_disabled),
    ));
}

fn push_table_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ParamBridgeMatrixUiState,
    layout: &ParamBridgeMatrixLayout,
    colors: &ParamBridgeMatrixThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.table_rect,
        radii: [6.0; 4],
        fill: ParamBridgeMatrixThemeColors::draw2d(colors.card_bg),
        stroke: ParamBridgeMatrixThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: layout.table_header_rect,
        fill: ParamBridgeMatrixThemeColors::draw2d(colors.panel_bg),
        stroke: ParamBridgeMatrixThemeColors::none(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let cols = compute_columns(layout.table_header_rect);
    let headers = [
        COPY_COL_SOURCE,
        COPY_COL_TARGET,
        COPY_COL_CURVE,
        COPY_COL_VALUE,
        COPY_COL_PHYSICAL,
        COPY_COL_STATUS,
        COPY_COL_ACTIONS,
    ];
    for (idx, label) in headers.iter().enumerate() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cols[idx].0,
                layout.table_header_rect.origin.y + 6.0,
                cols[idx].1,
                13.0,
            ),
            *label,
            9.0,
            ParamBridgeMatrixThemeColors::draw2d(colors.text_secondary),
        ));
    }

    let visible = visible_rows(state);
    if visible.is_empty() {
        let msg = if state.show_conflicts_only {
            COPY_EMPTY_CONFLICTS
        } else {
            COPY_EMPTY_ROWS
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.table_rect.origin.x + 16.0,
                layout.table_header_rect.origin.y + 42.0,
                260.0,
                16.0,
            ),
            msg,
            10.5,
            ParamBridgeMatrixThemeColors::draw2d(colors.text_secondary),
        ));
        return;
    }

    for (idx, geom) in layout.rows.iter().enumerate() {
        if let Some(row) = visible.get(idx) {
            push_row(
                cmds,
                idx,
                row,
                state.selected_binding == Some(row.binding_id),
                geom,
                &cols,
                colors,
            );
        }
    }
}

fn push_row(
    cmds: &mut Vec<Draw2dCommand>,
    idx: usize,
    row: &BridgeMatrixRowModel,
    selected: bool,
    geom: &crate::views::param_bridge_matrix_ui::state::RowGeometry,
    cols: &[(f32, f32); 7],
    colors: &ParamBridgeMatrixThemeColors,
) {
    let fill = if selected {
        colors.selection_fill
    } else if row.conflict {
        colors.status_warning_soft
    } else if idx % 2 == 1 {
        colors.row_alt_bg
    } else {
        colors.card_bg
    };
    let stroke = if selected {
        colors.selection_border
    } else if row.conflict {
        colors.status_warning
    } else {
        colors.border_subtle
    };

    cmds.push(Draw2dCommand::Rect {
        rect: geom.row_rect,
        fill: ParamBridgeMatrixThemeColors::draw2d(fill),
        stroke: ParamBridgeMatrixThemeColors::draw2d(stroke),
        stroke_width: if selected || row.conflict { 1.0 } else { 0.5 },
        opacity: if row.bypassed { 0.65 } else { 1.0 },
    });

    let ty = geom.row_rect.origin.y + (geom.row_rect.size.y - 12.0) * 0.5;
    cmds.push(Draw2dCommand::text(
        Rect::new(cols[0].0, ty, cols[0].1, 13.0),
        row.source_label_zh.as_str(),
        9.0,
        ParamBridgeMatrixThemeColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cols[1].0, ty, cols[1].1, 13.0),
        row.target_label_zh.as_str(),
        9.0,
        ParamBridgeMatrixThemeColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cols[2].0, ty, cols[2].1, 13.0),
        row.curve_label_zh.as_str(),
        9.0,
        ParamBridgeMatrixThemeColors::draw2d(colors.text_secondary),
    ));

    let norm = if row.normalized_value.is_finite() {
        row.normalized_value.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let bar_w = (cols[3].1 - 8.0).max(24.0);
    let bar_h = 6.0;
    let bar_y = geom.row_rect.origin.y + (geom.row_rect.size.y - bar_h) * 0.5;
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(cols[3].0, bar_y, bar_w, bar_h),
        fill: ParamBridgeMatrixThemeColors::draw2d(colors.panel_bg),
        stroke: ParamBridgeMatrixThemeColors::none(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let fill_color = if row.clamped {
        colors.status_warning
    } else {
        colors.accent_primary
    };
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(cols[3].0, bar_y, (bar_w * norm).max(2.0), bar_h),
        fill: ParamBridgeMatrixThemeColors::draw2d(fill_color),
        stroke: ParamBridgeMatrixThemeColors::none(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(cols[4].0, ty, cols[4].1, 13.0),
        row.physical_display.as_str(),
        9.0,
        ParamBridgeMatrixThemeColors::draw2d(colors.text_secondary),
    ));

    let (status_label, status_color) = if row.conflict {
        (COPY_BADGE_CONFLICT, colors.status_error)
    } else if row.clamped {
        (COPY_BADGE_CLAMPED, colors.status_warning)
    } else if row.bypassed {
        (COPY_BADGE_BYPASSED, colors.text_disabled)
    } else if row.locked {
        (COPY_BADGE_LOCKED, colors.accent_primary)
    } else {
        (COPY_BADGE_NORMAL, colors.status_success)
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(cols[5].0, ty, cols[5].1, 13.0),
        status_label,
        9.0,
        ParamBridgeMatrixThemeColors::draw2d(status_color),
    ));

    let lock_label = if row.locked {
        COPY_BTN_UNLOCK
    } else {
        COPY_BTN_LOCK
    };
    let lock_fill = if row.locked {
        colors.accent_soft
    } else {
        colors.panel_bg
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: geom.lock_btn_rect,
        radii: [3.0; 4],
        fill: ParamBridgeMatrixThemeColors::draw2d(lock_fill),
        stroke: ParamBridgeMatrixThemeColors::draw2d(colors.control_border),
        stroke_width: 0.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            geom.lock_btn_rect.origin.x + 6.0,
            geom.lock_btn_rect.origin.y + (geom.lock_btn_rect.size.y - 11.0) * 0.5,
            geom.lock_btn_rect.size.x - 10.0,
            12.0,
        ),
        lock_label,
        8.5,
        ParamBridgeMatrixThemeColors::draw2d(colors.text_primary),
    ));

    let bypass_label = if row.bypassed {
        COPY_BTN_ENABLE
    } else {
        COPY_BTN_BYPASS
    };
    let bypass_fill = if row.bypassed {
        colors.status_warning_soft
    } else {
        colors.panel_bg
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: geom.bypass_btn_rect,
        radii: [3.0; 4],
        fill: ParamBridgeMatrixThemeColors::draw2d(bypass_fill),
        stroke: ParamBridgeMatrixThemeColors::draw2d(colors.control_border),
        stroke_width: 0.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            geom.bypass_btn_rect.origin.x + 6.0,
            geom.bypass_btn_rect.origin.y + (geom.bypass_btn_rect.size.y - 11.0) * 0.5,
            geom.bypass_btn_rect.size.x - 10.0,
            12.0,
        ),
        bypass_label,
        8.5,
        ParamBridgeMatrixThemeColors::draw2d(colors.text_primary),
    ));
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ParamBridgeMatrixUiState,
    layout: &ParamBridgeMatrixLayout,
    colors: &ParamBridgeMatrixThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [5.0; 4],
        fill: ParamBridgeMatrixThemeColors::draw2d(colors.panel_bg),
        stroke: ParamBridgeMatrixThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let visible_len = visible_rows(state).len();
    let conflicts = count_conflicts(state);
    let clamped = count_clamped(state);

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_rect.origin.x + 10.0,
            layout.footer_rect.origin.y + 6.0,
            (layout.footer_rect.size.x - 180.0).max(160.0),
            14.0,
        ),
        format_row_summary_zh(state.rows.len(), visible_len, conflicts),
        9.0,
        ParamBridgeMatrixThemeColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_rect.origin.x + layout.footer_rect.size.x - 140.0,
            layout.footer_rect.origin.y + 6.0,
            130.0,
            14.0,
        ),
        format_clamped_count_zh(clamped),
        9.0,
        ParamBridgeMatrixThemeColors::draw2d(if clamped > 0 {
            colors.status_warning
        } else {
            colors.text_disabled
        }),
    ));
}

#[must_use]
fn compute_columns(header: Rect) -> [(f32, f32); 7] {
    let x = header.origin.x + 10.0;
    let w = (header.size.x - 20.0).max(280.0);
    let w0 = (w * 0.21).floor();
    let w1 = (w * 0.21).floor();
    let w2 = (w * 0.08).floor();
    let w3 = (w * 0.14).floor();
    let w4 = (w * 0.12).floor();
    let w5 = (w * 0.09).floor();
    let w6 = (w - w0 - w1 - w2 - w3 - w4 - w5).max(88.0);
    [
        (x, w0),
        (x + w0, w1),
        (x + w0 + w1, w2),
        (x + w0 + w1 + w2, w3),
        (x + w0 + w1 + w2 + w3, w4),
        (x + w0 + w1 + w2 + w3 + w4, w5),
        (x + w0 + w1 + w2 + w3 + w4 + w5, w6),
    ]
}
