use unbound_ui::widgets::Draw2dColor;

use crate::views::show_lighting_universe_hud_ui::copy::{
    COPY_ACTIVE_LABEL, COPY_CONFLICT_BADGE_ALERT, COPY_CONFLICT_BADGE_OK, COPY_EMPTY_HINT,
    COPY_FOOTER_HINT, COPY_FPS_LABEL, COPY_LEGEND_CONFLICT, COPY_LEGEND_HIGH, COPY_LEGEND_LOW,
    COPY_PEAK_LABEL, COPY_TITLE, COPY_UNIVERSE_LABEL,
};
use crate::views::show_lighting_universe_hud_ui::state::{
    DMX_UNIVERSE_CHANNELS, HUD_GRID_COLS, HUD_GRID_ROWS, SHOW_LIGHTING_HUD_PRIMITIVE_BUDGET,
    UniverseHudPalette, UniverseHudViewModel,
};
use crate::views::studio_theme::ssot::DawThemeId;

const CHROME_PRIMITIVE_COUNT: usize = 17;
const ROW_TICK_COUNT: usize = HUD_GRID_ROWS;
const COL_TICK_COUNT: usize = HUD_GRID_COLS / 4;

#[derive(Debug, Clone, PartialEq)]
pub enum HudDrawOp {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        fill: Draw2dColor,
        stroke: Draw2dColor,
        stroke_width: f32,
    },
    Text {
        x: f32,
        y: f32,
        size: f32,
        color: Draw2dColor,
        text: String,
    },
    ChannelCell {
        channel_index: u16,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        level: u8,
        has_conflict: bool,
        fill: Draw2dColor,
        stroke: Draw2dColor,
    },
}

fn sanitize_dim(value: f32) -> f32 {
    if value.is_finite() && value > 1.0 {
        value
    } else {
        1.0
    }
}

#[must_use]
pub fn estimate_hud_primitives(_vm: &UniverseHudViewModel) -> usize {
    let total = CHROME_PRIMITIVE_COUNT + DMX_UNIVERSE_CHANNELS + ROW_TICK_COUNT + COL_TICK_COUNT;
    if total > SHOW_LIGHTING_HUD_PRIMITIVE_BUDGET {
        SHOW_LIGHTING_HUD_PRIMITIVE_BUDGET
    } else {
        total
    }
}

#[must_use]
pub fn build_hud_draw_plan(vm: &UniverseHudViewModel, width: f32, height: f32) -> Vec<HudDrawOp> {
    build_hud_draw_plan_with_theme(vm, width, height, DawThemeId::Dark)
}

#[must_use]
pub fn build_hud_draw_plan_with_theme(
    vm: &UniverseHudViewModel,
    width: f32,
    height: f32,
    theme_id: DawThemeId,
) -> Vec<HudDrawOp> {
    let palette = UniverseHudPalette::from_theme(theme_id);
    let w = sanitize_dim(width);
    let h = sanitize_dim(height);
    let pad = (w.min(h) * 0.025).clamp(4.0, 14.0);
    let header_h = (h * 0.14).clamp(28.0, 48.0);
    let legend_h = (h * 0.07).clamp(18.0, 28.0);
    let footer_h = (h * 0.08).clamp(18.0, 26.0);
    let row_label_w = (w * 0.06).clamp(18.0, 36.0);
    let col_label_h = (h * 0.05).clamp(12.0, 20.0);

    let mut ops = Vec::with_capacity(estimate_hud_primitives(vm));

    ops.push(HudDrawOp::Rect {
        x: 0.0,
        y: 0.0,
        w,
        h,
        radius: 6.0,
        fill: palette.panel_bg,
        stroke: palette.border_strong,
        stroke_width: 1.0,
    });

    ops.push(HudDrawOp::Rect {
        x: pad,
        y: pad,
        w: (w - pad * 2.0).max(1.0),
        h: header_h,
        radius: 4.0,
        fill: palette.header_bg,
        stroke: palette.border_subtle,
        stroke_width: 1.0,
    });

    let title_text = format!(
        "{} · {} {}",
        COPY_TITLE, COPY_UNIVERSE_LABEL, vm.universe_id
    );
    ops.push(HudDrawOp::Text {
        x: pad + 10.0,
        y: pad + header_h * 0.62,
        size: (header_h * 0.36).clamp(10.0, 15.0),
        color: palette.text_primary,
        text: title_text,
    });

    let badge_h = (header_h * 0.62).clamp(16.0, 28.0);
    let badge_y = pad + (header_h - badge_h) * 0.5;
    let badge_w = (w * 0.14).clamp(52.0, 118.0);
    let badge_gap = 6.0;
    let mut cursor_x = (w - pad - badge_w - 6.0).max(pad);

    let conflict_count = vm.effective_conflict_count();
    let (conflict_bg, conflict_fg, conflict_text) = if conflict_count > 0 {
        (
            palette.status_error_soft,
            palette.status_error,
            format!("{} {}", COPY_CONFLICT_BADGE_ALERT, conflict_count),
        )
    } else {
        (
            palette.status_locked_soft,
            palette.status_locked,
            COPY_CONFLICT_BADGE_OK.to_string(),
        )
    };
    ops.push(HudDrawOp::Rect {
        x: cursor_x,
        y: badge_y,
        w: badge_w,
        h: badge_h,
        radius: 4.0,
        fill: conflict_bg,
        stroke: conflict_fg,
        stroke_width: 1.0,
    });
    ops.push(HudDrawOp::Text {
        x: cursor_x + 6.0,
        y: badge_y + badge_h * 0.68,
        size: (badge_h * 0.45).clamp(9.0, 12.0),
        color: conflict_fg,
        text: conflict_text,
    });

    cursor_x = (cursor_x - badge_w - badge_gap).max(pad);
    let (sync_bg, sync_fg) = palette.sync_colors(vm.sync_badge);
    ops.push(HudDrawOp::Rect {
        x: cursor_x,
        y: badge_y,
        w: badge_w,
        h: badge_h,
        radius: 4.0,
        fill: sync_bg,
        stroke: sync_fg,
        stroke_width: 1.0,
    });
    ops.push(HudDrawOp::Text {
        x: cursor_x + 6.0,
        y: badge_y + badge_h * 0.68,
        size: (badge_h * 0.45).clamp(9.0, 12.0),
        color: sync_fg,
        text: vm.sync_badge.label().to_string(),
    });

    cursor_x = (cursor_x - badge_w - badge_gap).max(pad);
    ops.push(HudDrawOp::Rect {
        x: cursor_x,
        y: badge_y,
        w: badge_w,
        h: badge_h,
        radius: 4.0,
        fill: palette.badge_bg,
        stroke: palette.border_subtle,
        stroke_width: 1.0,
    });
    ops.push(HudDrawOp::Text {
        x: cursor_x + 6.0,
        y: badge_y + badge_h * 0.68,
        size: (badge_h * 0.45).clamp(9.0, 12.0),
        color: palette.text_primary,
        text: format!("{} {}", COPY_FPS_LABEL, vm.format_fps()),
    });

    cursor_x = (cursor_x - badge_w - badge_gap).max(pad);
    ops.push(HudDrawOp::Rect {
        x: cursor_x,
        y: badge_y,
        w: badge_w,
        h: badge_h,
        radius: 4.0,
        fill: palette.badge_bg,
        stroke: palette.accent,
        stroke_width: 1.0,
    });
    ops.push(HudDrawOp::Text {
        x: cursor_x + 6.0,
        y: badge_y + badge_h * 0.68,
        size: (badge_h * 0.45).clamp(9.0, 12.0),
        color: palette.text_primary,
        text: vm.protocol_label.to_string(),
    });

    let matrix_y = pad + header_h + pad;
    let matrix_h = (h - matrix_y - legend_h - footer_h - pad * 3.0).max(24.0);
    let matrix_x = pad;
    let matrix_w = (w - pad * 2.0).max(24.0);

    ops.push(HudDrawOp::Rect {
        x: matrix_x,
        y: matrix_y,
        w: matrix_w,
        h: matrix_h,
        radius: 4.0,
        fill: palette.matrix_bg,
        stroke: palette.border_subtle,
        stroke_width: 1.0,
    });

    let grid_x = matrix_x + row_label_w;
    let grid_y = matrix_y + col_label_h;
    let grid_w = (matrix_w - row_label_w - 6.0).max(16.0);
    let grid_h = (matrix_h - col_label_h - 6.0).max(16.0);
    let cell_w = grid_w / HUD_GRID_COLS as f32;
    let cell_h = grid_h / HUD_GRID_ROWS as f32;
    let inner_pad = 1.0f32.min(cell_w * 0.15).min(cell_h * 0.15);

    for col_group in 0..COL_TICK_COUNT {
        let col = col_group * 4;
        let x = grid_x + col as f32 * cell_w + 2.0;
        ops.push(HudDrawOp::Text {
            x,
            y: matrix_y + col_label_h * 0.78,
            size: 9.0,
            color: palette.text_secondary,
            text: format!("{}", col + 1),
        });
    }

    for row in 0..HUD_GRID_ROWS {
        let y = grid_y + row as f32 * cell_h + cell_h * 0.72;
        let ch_start = row * HUD_GRID_COLS + 1;
        ops.push(HudDrawOp::Text {
            x: matrix_x + 4.0,
            y,
            size: 9.0,
            color: palette.text_secondary,
            text: format!("{ch_start}"),
        });
    }

    for idx in 0..DMX_UNIVERSE_CHANNELS {
        let row = idx / HUD_GRID_COLS;
        let col = idx % HUD_GRID_COLS;
        let level = vm.channel_levels[idx];
        let has_conflict = vm.conflict_mask[idx];
        let fill = palette.level_color(level, has_conflict);
        let stroke = if has_conflict {
            palette.status_error
        } else {
            palette.transparent
        };
        ops.push(HudDrawOp::ChannelCell {
            channel_index: idx as u16,
            x: grid_x + col as f32 * cell_w + inner_pad,
            y: grid_y + row as f32 * cell_h + inner_pad,
            w: (cell_w - inner_pad * 2.0).max(0.5),
            h: (cell_h - inner_pad * 2.0).max(0.5),
            level,
            has_conflict,
            fill,
            stroke,
        });
    }

    let legend_y = matrix_y + matrix_h + pad;
    ops.push(HudDrawOp::Rect {
        x: pad,
        y: legend_y,
        w: (w - pad * 2.0).max(1.0),
        h: legend_h,
        radius: 3.0,
        fill: palette.header_bg,
        stroke: palette.transparent,
        stroke_width: 0.0,
    });

    ops.push(HudDrawOp::Text {
        x: pad + 10.0,
        y: legend_y + legend_h * 0.68,
        size: 10.0,
        color: palette.text_secondary,
        text: COPY_LEGEND_LOW.to_string(),
    });
    ops.push(HudDrawOp::Text {
        x: pad + (w * 0.25).max(70.0),
        y: legend_y + legend_h * 0.68,
        size: 10.0,
        color: palette.status_warning,
        text: COPY_LEGEND_HIGH.to_string(),
    });
    ops.push(HudDrawOp::Text {
        x: pad + (w * 0.5).max(140.0),
        y: legend_y + legend_h * 0.68,
        size: 10.0,
        color: palette.status_error,
        text: COPY_LEGEND_CONFLICT.to_string(),
    });

    let active = vm.active_channel_count();
    let peak = vm.peak_level();
    let footer_text = if active == 0 {
        format!("{COPY_EMPTY_HINT} · {COPY_FOOTER_HINT}")
    } else {
        format!("{COPY_ACTIVE_LABEL} {active}/512 · {COPY_PEAK_LABEL} {peak} · {COPY_FOOTER_HINT}")
    };
    let footer_y = legend_y + legend_h + pad + footer_h * 0.62;
    ops.push(HudDrawOp::Text {
        x: pad + 4.0,
        y: footer_y,
        size: 10.0,
        color: palette.text_secondary,
        text: footer_text,
    });

    ops
}
