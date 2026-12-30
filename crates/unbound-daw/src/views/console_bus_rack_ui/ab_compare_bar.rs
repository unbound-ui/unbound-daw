use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::console_bus_rack_ui::copy::{
    COPY_AB_SLOT_A, COPY_AB_SLOT_B, COPY_BTN_AUTO_GAIN, COPY_BTN_BYPASS_OFF, COPY_BTN_BYPASS_ON,
    COPY_BTN_COPY_A_TO_B, COPY_LABEL_CALIBRATED, COPY_PANEL_TITLE, format_delta_level_badge,
    format_delta_thd_badge, tape_formula_label,
};
use crate::views::console_bus_rack_ui::state::{
    AB_COMPARE_BAR_MAX_PRIMITIVES, AbSnapshotSlot, ConsoleBusRackState,
};
use crate::views::console_bus_rack_ui::theme_bridge::ConsoleBusRackColors;

fn push_pill_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    active_fill: crate::views::studio_theme::palette::Rgba8,
    active_text: crate::views::studio_theme::palette::Rgba8,
    colors: &ConsoleBusRackColors,
) {
    let (fill, stroke, text_color) = if active {
        (active_fill, active_fill, active_text)
    } else {
        (colors.card_bg, colors.control_border, colors.text_primary)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: ConsoleBusRackColors::draw2d(fill),
        stroke: ConsoleBusRackColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + 5.0,
            (rect.size.x - 16.0).max(20.0),
            16.0,
        ),
        label,
        10.5,
        ConsoleBusRackColors::draw2d(text_color),
    ));
}

pub fn push_ab_compare_bar_commands(
    state: &ConsoleBusRackState,
    rect: Rect,
    colors: &ConsoleBusRackColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: ConsoleBusRackColors::draw2d(colors.panel_bg),
        stroke: ConsoleBusRackColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let row1_y = rect.origin.y + 8.0;
    let row_h = 26.0;

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, row1_y + 4.0, 198.0, 20.0),
        COPY_PANEL_TITLE,
        13.5,
        ConsoleBusRackColors::draw2d(colors.text_primary),
    ));

    let ab_a_rect = Rect::new(rect.origin.x + 214.0, row1_y, 62.0, row_h);
    push_pill_button(
        cmds,
        ab_a_rect,
        COPY_AB_SLOT_A,
        state.active_snapshot == AbSnapshotSlot::SlotA,
        colors.accent_primary,
        colors.text_on_accent,
        colors,
    );

    let ab_b_rect = Rect::new(rect.origin.x + 280.0, row1_y, 62.0, row_h);
    push_pill_button(
        cmds,
        ab_b_rect,
        COPY_AB_SLOT_B,
        state.active_snapshot == AbSnapshotSlot::SlotB,
        colors.accent_primary,
        colors.text_on_accent,
        colors,
    );

    let copy_rect = Rect::new(rect.origin.x + 350.0, row1_y, 78.0, row_h);
    push_pill_button(
        cmds,
        copy_rect,
        COPY_BTN_COPY_A_TO_B,
        false,
        colors.accent_soft,
        colors.text_primary,
        colors,
    );

    let auto_gain_rect = Rect::new(rect.origin.x + 436.0, row1_y, 178.0, row_h);
    push_pill_button(
        cmds,
        auto_gain_rect,
        COPY_BTN_AUTO_GAIN,
        state.auto_gain_calibrated,
        colors.status_success,
        colors.canvas_bg,
        colors,
    );

    let bypass_rect = Rect::new(rect.origin.x + 622.0, row1_y, 76.0, row_h);
    let bypass_label = if state.bypass_active {
        COPY_BTN_BYPASS_ON
    } else {
        COPY_BTN_BYPASS_OFF
    };
    push_pill_button(
        cmds,
        bypass_rect,
        bypass_label,
        state.bypass_active,
        colors.status_warning,
        colors.canvas_bg,
        colors,
    );

    let right_edge = rect.origin.x + rect.size.x - 12.0;
    let delta_lvl_w = 128.0;
    let delta_thd_w = 114.0;
    let delta_lvl_rect = Rect::new(right_edge - delta_lvl_w, row1_y, delta_lvl_w, row_h);
    let delta_thd_rect = Rect::new(
        delta_lvl_rect.origin.x - 8.0 - delta_thd_w,
        row1_y,
        delta_thd_w,
        row_h,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: delta_thd_rect,
        radii: [5.0; 4],
        fill: ConsoleBusRackColors::draw2d(colors.lcd_bg),
        stroke: ConsoleBusRackColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let thd_text = format_delta_thd_badge(state.delta_thd_percent);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            delta_thd_rect.origin.x + 8.0,
            delta_thd_rect.origin.y + 5.0,
            delta_thd_w - 16.0,
            16.0,
        ),
        &thd_text,
        10.5,
        ConsoleBusRackColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: delta_lvl_rect,
        radii: [5.0; 4],
        fill: ConsoleBusRackColors::draw2d(colors.lcd_bg),
        stroke: ConsoleBusRackColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let lvl_text = format_delta_level_badge(state.delta_level_db);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            delta_lvl_rect.origin.x + 8.0,
            delta_lvl_rect.origin.y + 5.0,
            delta_lvl_w - 16.0,
            16.0,
        ),
        &lvl_text,
        10.5,
        ConsoleBusRackColors::draw2d(colors.lcd_digits),
    ));

    let row2_y = rect.origin.y + 42.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            row2_y,
            (rect.size.x * 0.56).max(260.0),
            16.0,
        ),
        &state.status_summary_zh,
        10.0,
        ConsoleBusRackColors::draw2d(colors.text_secondary),
    ));

    let meta_text = format!(
        "已联动 {} 组 · 配方：{} · {}",
        state.active_linked_group_count(),
        tape_formula_label(state.formula_tag),
        if state.auto_gain_calibrated {
            COPY_LABEL_CALIBRATED
        } else {
            COPY_BTN_BYPASS_OFF
        }
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(right_edge - 340.0, row2_y, 340.0, 16.0),
        &meta_text,
        10.0,
        ConsoleBusRackColors::draw2d(colors.text_secondary),
    ));

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= AB_COMPARE_BAR_MAX_PRIMITIVES);
    count
}
