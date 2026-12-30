use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::saturator_topology_console_ui::copy::{
    COPY_ADAA_LABEL, COPY_CONSOLE_TITLE, COPY_COPY_SLOT, COPY_NEXT_PRESET, COPY_PREV_PRESET,
    COPY_SLOT_A, COPY_SLOT_B, adaa_order_name_zh, category_name_zh, format_auto_comp_zh,
    format_phase_toggle_zh, format_preset_readout_zh, theme_name_zh,
};
use crate::views::saturator_topology_console_ui::state::{
    CONSOLE_CATEGORY_COUNT, SaturatorConsoleAction, SaturatorConsoleLayout,
    SaturatorConsoleViewState, rect_contains,
};
use crate::views::saturator_topology_console_ui::theme_bridge::SaturatorConsoleThemeColors;

pub const PRESET_AB_BAR_MAX_PRIMITIVES: usize = 280;

pub fn push_preset_ab_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SaturatorConsoleViewState,
    layout: &SaturatorConsoleLayout,
    colors: &SaturatorConsoleThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.preset_bar_rect,
        radii: [8.0; 4],
        fill: SaturatorConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: SaturatorConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.title_rect,
        radii: [5.0; 4],
        fill: SaturatorConsoleThemeColors::draw2d(colors.card_bg),
        stroke: SaturatorConsoleThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.title_rect, 8.0, 4.0),
        COPY_CONSOLE_TITLE,
        11.0,
        SaturatorConsoleThemeColors::draw2d(colors.text_primary),
    ));

    let active_cat = (state.active_category_index as usize) % CONSOLE_CATEGORY_COUNT;
    for (idx, pill) in layout.category_pills.iter().enumerate() {
        let selected = idx == active_cat;
        let fill = if selected {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let stroke = if selected {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let text_color = if selected {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: *pill,
            radii: [5.0; 4],
            fill: SaturatorConsoleThemeColors::draw2d(fill),
            stroke: SaturatorConsoleThemeColors::draw2d(stroke),
            stroke_width: if selected { 1.3 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            inset_text_rect(*pill, 6.0, 4.0),
            category_name_zh(idx as u8),
            10.5,
            SaturatorConsoleThemeColors::draw2d(text_color),
        ));
    }

    push_button(
        cmds,
        layout.prev_preset_btn,
        COPY_PREV_PRESET,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        10.0,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.preset_lcd_rect,
        radii: [5.0; 4],
        fill: SaturatorConsoleThemeColors::draw2d(colors.lcd_bg),
        stroke: SaturatorConsoleThemeColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.preset_lcd_rect, 8.0, 4.0),
        format_preset_readout_zh(state.active_preset_id),
        10.5,
        SaturatorConsoleThemeColors::draw2d(colors.lcd_digits),
    ));

    push_button(
        cmds,
        layout.next_preset_btn,
        COPY_NEXT_PRESET,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        10.0,
    );

    let slot_a_active = state.active_slot.is_multiple_of(2);
    let slot_a_fill = if slot_a_active {
        colors.accent_primary
    } else {
        colors.card_bg
    };
    let slot_b_fill = if !slot_a_active {
        colors.accent_primary
    } else {
        colors.card_bg
    };
    push_button(
        cmds,
        layout.slot_a_btn,
        COPY_SLOT_A,
        slot_a_fill,
        if slot_a_active {
            colors.focus_ring
        } else {
            colors.control_border
        },
        if slot_a_active {
            colors.best_readable_text_on(slot_a_fill)
        } else {
            colors.text_primary
        },
        10.0,
    );
    push_button(
        cmds,
        layout.slot_b_btn,
        COPY_SLOT_B,
        slot_b_fill,
        if !slot_a_active {
            colors.focus_ring
        } else {
            colors.control_border
        },
        if !slot_a_active {
            colors.best_readable_text_on(slot_b_fill)
        } else {
            colors.text_primary
        },
        10.0,
    );
    push_button(
        cmds,
        layout.copy_slot_btn,
        COPY_COPY_SLOT,
        colors.overlay_bg,
        colors.border_strong,
        colors.text_primary,
        10.0,
    );

    let phase_fill = if state.linear_phase {
        colors.selection_fill
    } else {
        colors.card_bg
    };
    let phase_stroke = if state.linear_phase {
        colors.selection_border
    } else {
        colors.control_border
    };
    push_button(
        cmds,
        layout.phase_toggle_btn,
        &format_phase_toggle_zh(state.linear_phase),
        phase_fill,
        phase_stroke,
        colors.best_readable_text_on(phase_fill),
        10.0,
    );

    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.adaa_label_rect, 2.0, 4.0),
        COPY_ADAA_LABEL,
        10.0,
        SaturatorConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    let current_order = state.active_band().adaa_order_index % 3;
    for (order_idx, btn) in layout.adaa_btns.iter().enumerate() {
        let active = order_idx == current_order as usize;
        let fill = if active {
            colors.status_success
        } else {
            colors.card_bg
        };
        let stroke = if active {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let text_color = if active {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        push_button(
            cmds,
            *btn,
            adaa_order_name_zh(order_idx as u8),
            fill,
            stroke,
            text_color,
            10.0,
        );
    }

    let comp_fill = if state.auto_level_comp {
        colors.status_warning
    } else {
        colors.card_bg
    };
    let comp_stroke = if state.auto_level_comp {
        colors.focus_ring
    } else {
        colors.control_border
    };
    let comp_text = if state.auto_level_comp {
        colors.best_readable_text_on(comp_fill)
    } else {
        colors.text_primary
    };
    push_button(
        cmds,
        layout.auto_comp_btn,
        &format_auto_comp_zh(state.auto_level_comp),
        comp_fill,
        comp_stroke,
        comp_text,
        10.0,
    );

    push_button(
        cmds,
        layout.theme_badge_rect,
        theme_name_zh(colors.theme_id),
        colors.accent_primary,
        colors.focus_ring,
        colors.best_readable_text_on(colors.accent_primary),
        10.0,
    );
}

#[must_use]
pub fn hit_test_preset_ab_bar(
    state: &SaturatorConsoleViewState,
    layout: &SaturatorConsoleLayout,
    x: f32,
    y: f32,
) -> Option<SaturatorConsoleAction> {
    for (idx, pill) in layout.category_pills.iter().enumerate() {
        if rect_contains(*pill, x, y) {
            return Some(SaturatorConsoleAction::SelectPreset((idx as u16) * 4));
        }
    }
    if rect_contains(layout.prev_preset_btn, x, y) {
        return Some(SaturatorConsoleAction::StepPreset(-1));
    }
    if rect_contains(layout.next_preset_btn, x, y) {
        return Some(SaturatorConsoleAction::StepPreset(1));
    }
    if rect_contains(layout.slot_a_btn, x, y) {
        return Some(SaturatorConsoleAction::SwitchAbSlot(0));
    }
    if rect_contains(layout.slot_b_btn, x, y) {
        return Some(SaturatorConsoleAction::SwitchAbSlot(1));
    }
    if rect_contains(layout.copy_slot_btn, x, y) {
        return Some(SaturatorConsoleAction::CopyActiveSlotToOther);
    }
    if rect_contains(layout.phase_toggle_btn, x, y) {
        return Some(SaturatorConsoleAction::ToggleLinearPhase);
    }
    let band = state.active_band_index() as u8;
    for (order_idx, btn) in layout.adaa_btns.iter().enumerate() {
        if rect_contains(*btn, x, y) {
            return Some(SaturatorConsoleAction::SetAdaaOrder(band, order_idx as u8));
        }
    }
    if rect_contains(layout.auto_comp_btn, x, y) {
        return Some(SaturatorConsoleAction::ToggleAutoLevelComp);
    }
    None
}

fn push_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: crate::views::studio_theme::palette::Rgba8,
    stroke: crate::views::studio_theme::palette::Rgba8,
    text_color: crate::views::studio_theme::palette::Rgba8,
    font_size: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: SaturatorConsoleThemeColors::draw2d(fill),
        stroke: SaturatorConsoleThemeColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(rect, 6.0, 4.0),
        label,
        font_size,
        SaturatorConsoleThemeColors::draw2d(text_color),
    ));
}

fn inset_text_rect(rect: Rect, pad_x: f32, pad_y: f32) -> Rect {
    Rect::new(
        rect.origin.x + pad_x,
        rect.origin.y + pad_y,
        (rect.size.x - pad_x * 2.0).max(8.0),
        (rect.size.y - pad_y * 2.0).max(10.0),
    )
}
