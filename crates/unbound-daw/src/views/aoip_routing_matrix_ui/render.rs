use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::aoip_routing_matrix_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_AXIS_CORNER_SUB, COPY_AXIS_CORNER_TITLE,
    COPY_EMPTY_MATRIX_HINT, COPY_LINK_LEGEND, format_budget_zh, format_cell_short_zh,
    format_cell_status_zh, format_matrix_summary_zh, format_snapshot_zh,
    format_viewport_window_zh,
};
use crate::views::aoip_routing_matrix_ui::state::{
    AOIP_ROUTING_MATRIX_PRIMITIVE_BUDGET, AoipRoutingMatrixViewState, MatrixCellStatus,
    RoutingMatrixAxisItem, RoutingMatrixLayout, estimate_routing_matrix_primitives,
    layout_routing_matrix_hit_rects,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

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

pub const KEY_AOIP_ROUTING_MATRIX_ROOT: u64 = canvas_key("daw_aoip_routing_matrix_root");
pub const KEY_AOIP_ROUTING_MATRIX_CANVAS: u64 = canvas_key("daw_aoip_routing_matrix_canvas");
pub const TRANSPARENT_BORDER_TOKEN: Token = Token::NONE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MatrixColors {
    canvas_bg: Rgba8,
    panel_bg: Rgba8,
    card_bg: Rgba8,
    overlay_bg: Rgba8,
    border_subtle: Rgba8,
    border_strong: Rgba8,
    text_primary: Rgba8,
    text_secondary: Rgba8,
    text_disabled: Rgba8,
    accent_primary: Rgba8,
    accent_soft: Rgba8,
    success: Rgba8,
    success_soft: Rgba8,
    warning: Rgba8,
    warning_soft: Rgba8,
    error: Rgba8,
    error_soft: Rgba8,
    locked_accent: Rgba8,
    locked_soft: Rgba8,
}

impl MatrixColors {
    const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            success: tokens.status.success,
            success_soft: tokens.status.success_soft,
            warning: tokens.status.warning,
            warning_soft: tokens.status.warning_soft,
            error: tokens.status.error,
            error_soft: tokens.status.error_soft,
            locked_accent: tokens.status.collab_diff,
            locked_soft: tokens.status.collab_diff_soft,
        }
    }

    const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    const fn transparent_stroke(self) -> Draw2dColor {
        self.canvas_bg.with_alpha(0).to_draw2d()
    }

    const fn cell_palette(self, status: MatrixCellStatus) -> (Rgba8, Rgba8, Rgba8) {
        match status {
            MatrixCellStatus::Unpatched => (self.card_bg, self.border_subtle, self.text_disabled),
            MatrixCellStatus::PatchedPrimary => {
                (self.accent_soft, self.accent_primary, self.text_primary)
            }
            MatrixCellStatus::PatchedSecondary => {
                (self.warning_soft, self.warning, self.text_primary)
            }
            MatrixCellStatus::PatchedHitlessBoth => {
                (self.success_soft, self.success, self.text_primary)
            }
            MatrixCellStatus::Muted => (self.overlay_bg, self.border_strong, self.text_secondary),
            MatrixCellStatus::Locked => {
                (self.locked_soft, self.locked_accent, self.text_primary)
            }
            MatrixCellStatus::Fault => (self.error_soft, self.error, self.error),
        }
    }
}

#[must_use]
pub fn build_aoip_routing_matrix_commands(
    state: &AoipRoutingMatrixViewState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let bounds = (0.0_f32, 0.0_f32, viewport_size.x, viewport_size.y);
    let layout = RoutingMatrixLayout::compute(bounds);
    let colors = MatrixColors::for_theme(theme_id);
    let budget = estimate_routing_matrix_primitives(state);
    let mut cmds = Vec::with_capacity(budget.estimated_primitives.max(64));

    push_header(&mut cmds, state, &layout, colors, budget.estimated_primitives);
    push_legend(&mut cmds, &layout, colors);
    push_axes_and_grid(&mut cmds, state, bounds, &layout, colors);
    push_footer(&mut cmds, state, &layout, colors);

    cmds.truncate(AOIP_ROUTING_MATRIX_PRIMITIVE_BUDGET);
    cmds
}

pub fn build_aoip_routing_matrix_view(
    state: &AoipRoutingMatrixViewState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = RoutingMatrixLayout::compute((0.0, 0.0, viewport_size.x, viewport_size.y));
    let colors = MatrixColors::for_theme(theme_id);
    let cmds = build_aoip_routing_matrix_commands(state, viewport_size, theme_id);
    let primitive_count = cmds.len();

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_AOIP_ROUTING_MATRIX_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_AOIP_ROUTING_MATRIX_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_AOIP_ROUTING_MATRIX_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_AOIP_ROUTING_MATRIX_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    primitive_count
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AoipRoutingMatrixViewState,
    layout: &RoutingMatrixLayout,
    colors: MatrixColors,
    estimated_primitives: usize,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: MatrixColors::draw2d(colors.canvas_bg),
        stroke: colors.transparent_stroke(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let h = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: h,
        radii: [8.0; 4],
        fill: MatrixColors::draw2d(colors.panel_bg),
        stroke: MatrixColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(h.origin.x + 12.0, h.origin.y + 8.0, 260.0, 18.0),
        state.title_zh,
        14.0,
        MatrixColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(h.origin.x + 12.0, h.origin.y + 26.0, 260.0, 14.0),
        format_snapshot_zh(&state.active_snapshot_zh),
        10.0,
        MatrixColors::draw2d(colors.text_secondary),
    ));

    let fault_count = state.count_by_status(MatrixCellStatus::Fault);
    let summary = format_matrix_summary_zh(
        state.rows_tx.len(),
        state.cols_rx.len(),
        state.count_patched(),
        fault_count,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            h.origin.x + h.size.x - 350.0,
            h.origin.y + 14.0,
            230.0,
            16.0,
        ),
        summary,
        10.5,
        MatrixColors::draw2d(if fault_count > 0 {
            colors.error
        } else {
            colors.text_primary
        }),
    ));

    let badge_rect = Rect::new(h.origin.x + h.size.x - 112.0, h.origin.y + 10.0, 100.0, 24.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: MatrixColors::draw2d(colors.card_bg),
        stroke: MatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 5.0,
            badge_rect.size.x - 16.0,
            14.0,
        ),
        format_budget_zh(estimated_primitives, AOIP_ROUTING_MATRIX_PRIMITIVE_BUDGET),
        9.5,
        MatrixColors::draw2d(colors.accent_primary),
    ));
}

fn push_legend(
    cmds: &mut Vec<Draw2dCommand>,
    layout: &RoutingMatrixLayout,
    colors: MatrixColors,
) {
    let l = layout.legend_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: l,
        radii: [6.0; 4],
        fill: MatrixColors::draw2d(colors.panel_bg),
        stroke: MatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let item_w = (l.size.x - 16.0) / (MatrixCellStatus::ALL.len() as f32);
    for (idx, status) in MatrixCellStatus::ALL.iter().enumerate() {
        let (fill, stroke, text_color) = colors.cell_palette(*status);
        let x = l.origin.x + 8.0 + (idx as f32) * item_w;
        let dot_x = x + 6.0;
        let dot_y = l.origin.y + l.size.y * 0.5;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(dot_x, dot_y),
            radius: 4.5,
            fill: MatrixColors::draw2d(fill),
            stroke: MatrixColors::draw2d(stroke),
            stroke_width: 1.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 15.0, l.origin.y + 7.0, (item_w - 18.0).max(24.0), 14.0),
            format_cell_status_zh(*status),
            9.5,
            MatrixColors::draw2d(text_color),
        ));
    }
}

fn push_axes_and_grid(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AoipRoutingMatrixViewState,
    bounds: (f32, f32, f32, f32),
    layout: &RoutingMatrixLayout,
    colors: MatrixColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.corner_rect,
        radii: [6.0; 4],
        fill: MatrixColors::draw2d(colors.panel_bg),
        stroke: MatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.corner_rect.origin.x + 10.0,
            layout.corner_rect.origin.y + 10.0,
            layout.corner_rect.size.x - 20.0,
            16.0,
        ),
        COPY_AXIS_CORNER_TITLE,
        10.5,
        MatrixColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.corner_rect.origin.x + 10.0,
            layout.corner_rect.origin.y + 29.0,
            layout.corner_rect.size.x - 20.0,
            14.0,
        ),
        COPY_AXIS_CORNER_SUB,
        9.0,
        MatrixColors::draw2d(colors.text_secondary),
    ));

    let hit_rects = layout_routing_matrix_hit_rects(state, bounds);
    let (r_start, r_end) = state.visible_row_range();
    let (c_start, c_end) = state.visible_col_range();
    let visible_rows = r_end.saturating_sub(r_start);
    let visible_cols = c_end.saturating_sub(c_start);

    if visible_rows == 0 || visible_cols == 0 || hit_rects.is_empty() {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.grid_rect,
            radii: [6.0; 4],
            fill: MatrixColors::draw2d(colors.panel_bg),
            stroke: MatrixColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.grid_rect.origin.x + 14.0,
                layout.grid_rect.origin.y + 16.0,
                layout.grid_rect.size.x - 28.0,
                16.0,
            ),
            COPY_EMPTY_MATRIX_HINT,
            11.0,
            MatrixColors::draw2d(colors.text_secondary),
        ));
        return;
    }

    let first_col_w = hit_rects[0].w;
    let first_row_h = hit_rects[0].h;

    for (vc, col_idx) in (c_start..c_end).enumerate() {
        let Some(item) = state.cols_rx.get(col_idx) else {
            continue;
        };
        let x = layout.rx_axis_rect.origin.x + (vc as f32) * (first_col_w + 2.0);
        let rect = Rect::new(x, layout.rx_axis_rect.origin.y, first_col_w, layout.rx_axis_rect.size.y);
        push_rx_header_item(cmds, rect, item, colors);
    }

    for (vr, row_idx) in (r_start..r_end).enumerate() {
        let Some(item) = state.rows_tx.get(row_idx) else {
            continue;
        };
        let y = layout.tx_axis_rect.origin.y + (vr as f32) * (first_row_h + 2.0);
        let rect = Rect::new(layout.tx_axis_rect.origin.x, y, layout.tx_axis_rect.size.x, first_row_h);
        push_tx_header_item(cmds, rect, item, colors);
    }

    for hit in &hit_rects {
        let status = state.status_at(hit.row, hit.col);
        let (fill, stroke, text_color) = colors.cell_palette(status);
        let cell_rect = Rect::new(hit.x, hit.y, hit.w, hit.h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: cell_rect,
            radii: [4.0; 4],
            fill: MatrixColors::draw2d(fill),
            stroke: MatrixColors::draw2d(stroke),
            stroke_width: if status.is_patched() { 1.2 } else { 0.8 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                hit.x + 2.0,
                hit.y + (hit.h - 12.0) * 0.5,
                (hit.w - 4.0).max(10.0),
                12.0,
            ),
            format_cell_short_zh(status),
            9.5,
            MatrixColors::draw2d(text_color),
        ));
        if status.is_patched() {
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(hit.x + hit.w - 6.0, hit.y + 6.0),
                radius: 2.2,
                fill: MatrixColors::draw2d(stroke),
                stroke: colors.transparent_stroke(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }
}

fn push_rx_header_item(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    item: &RoutingMatrixAxisItem,
    colors: MatrixColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: MatrixColors::draw2d(colors.panel_bg),
        stroke: MatrixColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 4.0, rect.origin.y + 4.0, (rect.size.x - 8.0).max(12.0), 12.0),
        item.room_label_zh.clone(),
        8.5,
        MatrixColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 4.0, rect.origin.y + 18.0, (rect.size.x - 8.0).max(12.0), 13.0),
        item.channel_label_zh.clone(),
        9.0,
        MatrixColors::draw2d(colors.text_primary),
    ));
    let led_y = rect.origin.y + rect.size.y - 9.0;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + rect.size.x * 0.5 - 6.0, led_y),
        radius: 3.0,
        fill: MatrixColors::draw2d(if item.primary_up {
            colors.success
        } else {
            colors.error
        }),
        stroke: colors.transparent_stroke(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + rect.size.x * 0.5 + 6.0, led_y),
        radius: 3.0,
        fill: MatrixColors::draw2d(if item.secondary_up {
            colors.success
        } else {
            colors.error
        }),
        stroke: colors.transparent_stroke(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn push_tx_header_item(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    item: &RoutingMatrixAxisItem,
    colors: MatrixColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: MatrixColors::draw2d(colors.panel_bg),
        stroke: MatrixColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    let led_y = rect.origin.y + rect.size.y * 0.5;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 9.0, led_y),
        radius: 3.0,
        fill: MatrixColors::draw2d(if item.primary_up {
            colors.success
        } else {
            colors.error
        }),
        stroke: colors.transparent_stroke(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 19.0, led_y),
        radius: 3.0,
        fill: MatrixColors::draw2d(if item.secondary_up {
            colors.success
        } else {
            colors.error
        }),
        stroke: colors.transparent_stroke(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 28.0,
            rect.origin.y + (rect.size.y - 12.0) * 0.5,
            (rect.size.x - 32.0).max(16.0),
            12.0,
        ),
        format!("{} · {}", item.room_label_zh, item.channel_label_zh),
        9.0,
        MatrixColors::draw2d(colors.text_primary),
    ));
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AoipRoutingMatrixViewState,
    layout: &RoutingMatrixLayout,
    colors: MatrixColors,
) {
    let f = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: f,
        radii: [6.0; 4],
        fill: MatrixColors::draw2d(colors.panel_bg),
        stroke: MatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let (r_start, r_end) = state.visible_row_range();
    let (c_start, c_end) = state.visible_col_range();
    let window_text = format_viewport_window_zh(
        state.viewport_row_offset,
        r_end.saturating_sub(r_start),
        state.rows_tx.len(),
        state.viewport_col_offset,
        c_end.saturating_sub(c_start),
        state.cols_rx.len(),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(f.origin.x + 12.0, f.origin.y + 6.0, 260.0, 14.0),
        window_text,
        9.5,
        MatrixColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(f.origin.x + f.size.x - 270.0, f.origin.y + 6.0, 258.0, 14.0),
        COPY_LINK_LEGEND,
        9.5,
        MatrixColors::draw2d(colors.text_secondary),
    ));
}
