use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::organ_register_console_ui::copy::{
    COPY_CONSOLE_TITLE, COPY_COPY_SLOT, COPY_NEXT_PRESET, COPY_PREV_PRESET, COPY_SLOT_A,
    COPY_SLOT_B, category_name_zh, format_preset_readout_zh, manual_name_zh, theme_name_zh,
    tonewheel_model_name_zh,
};
use crate::views::organ_register_console_ui::state::{
    ORGAN_CATEGORY_COUNT, ORGAN_MANUAL_COUNT, ORGAN_TONEWHEEL_MODEL_COUNT, OrganConsoleAction,
    OrganConsoleLayout, OrganConsoleViewState, rect_contains,
};
use crate::views::organ_register_console_ui::theme_bridge::OrganConsoleThemeColors;

pub const PRESET_MANUAL_BAR_MAX_PRIMITIVES: usize = 280;

pub fn push_preset_manual_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &OrganConsoleViewState,
    layout: &OrganConsoleLayout,
    colors: &OrganConsoleThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.preset_bar_rect,
        radii: [8.0; 4],
        fill: OrganConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: OrganConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.title_rect,
        radii: [5.0; 4],
        fill: OrganConsoleThemeColors::draw2d(colors.card_bg),
        stroke: OrganConsoleThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.title_rect, 8.0, 4.0),
        COPY_CONSOLE_TITLE,
        11.0,
        OrganConsoleThemeColors::draw2d(colors.text_primary),
    ));

    let active_cat = (state.active_category_index as usize) % ORGAN_CATEGORY_COUNT;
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
        push_button(
            cmds,
            *pill,
            category_name_zh(idx as u8),
            fill,
            stroke,
            text_color,
            10.5,
            if selected { 1.3 } else { 0.9 },
        );
    }

    push_button(
        cmds,
        layout.theme_badge_rect,
        theme_name_zh(colors.theme_id),
        colors.accent_primary,
        colors.focus_ring,
        colors.best_readable_text_on(colors.accent_primary),
        10.0,
        1.1,
    );

    push_button(
        cmds,
        layout.prev_preset_btn,
        COPY_PREV_PRESET,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        10.0,
        0.9,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.preset_lcd_rect,
        radii: [5.0; 4],
        fill: OrganConsoleThemeColors::draw2d(colors.lcd_bg),
        stroke: OrganConsoleThemeColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.preset_lcd_rect, 8.0, 4.0),
        format_preset_readout_zh(state.active_preset_id, &state.active_preset_name_zh),
        10.5,
        OrganConsoleThemeColors::draw2d(colors.lcd_digits),
    ));

    push_button(
        cmds,
        layout.next_preset_btn,
        COPY_NEXT_PRESET,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        10.0,
        0.9,
    );

    let slot_a_active = state.active_ab_slot.is_multiple_of(2);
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
        if slot_a_active { 1.3 } else { 0.9 },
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
        if !slot_a_active { 1.3 } else { 0.9 },
    );
    push_button(
        cmds,
        layout.copy_slot_btn,
        COPY_COPY_SLOT,
        colors.overlay_bg,
        colors.border_strong,
        colors.text_primary,
        10.0,
        0.9,
    );

    let active_model = (state.tonewheel_model_index as usize) % ORGAN_TONEWHEEL_MODEL_COUNT;
    for (idx, btn) in layout.tonewheel_btns.iter().enumerate() {
        let selected = idx == active_model;
        let fill = if selected {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke = if selected {
            colors.selection_border
        } else {
            colors.control_border
        };
        let text_color = if selected {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        push_button(
            cmds,
            *btn,
            tonewheel_model_name_zh(idx as u8),
            fill,
            stroke,
            text_color,
            9.5,
            if selected { 1.4 } else { 0.9 },
        );
    }

    let active_manual = (state.active_manual_index as usize) % ORGAN_MANUAL_COUNT;
    for (idx, btn) in layout.manual_btns.iter().enumerate() {
        let selected = idx == active_manual;
        let accent = colors.manual_accents[idx];
        let fill = if selected {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke = if selected {
            accent
        } else {
            colors.control_border
        };
        let text_color = if selected {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        push_button(
            cmds,
            *btn,
            manual_name_zh(idx as u8),
            fill,
            stroke,
            text_color,
            9.5,
            if selected { 1.5 } else { 0.9 },
        );
    }
}

#[must_use]
pub fn hit_test_preset_manual_bar(
    layout: &OrganConsoleLayout,
    x: f32,
    y: f32,
) -> Option<OrganConsoleAction> {
    for (idx, pill) in layout.category_pills.iter().enumerate() {
        if rect_contains(*pill, x, y) {
            return Some(OrganConsoleAction::SelectCategory(idx as u8));
        }
    }
    if rect_contains(layout.prev_preset_btn, x, y) {
        return Some(OrganConsoleAction::PrevPreset);
    }
    if rect_contains(layout.next_preset_btn, x, y) {
        return Some(OrganConsoleAction::NextPreset);
    }
    if rect_contains(layout.slot_a_btn, x, y) {
        return Some(OrganConsoleAction::SwitchAbSlot(0));
    }
    if rect_contains(layout.slot_b_btn, x, y) {
        return Some(OrganConsoleAction::SwitchAbSlot(1));
    }
    if rect_contains(layout.copy_slot_btn, x, y) {
        return Some(OrganConsoleAction::CopyActiveSlotToInactive);
    }
    for (idx, btn) in layout.tonewheel_btns.iter().enumerate() {
        if rect_contains(*btn, x, y) {
            return Some(OrganConsoleAction::SelectTonewheelModel(idx as u8));
        }
    }
    for (idx, btn) in layout.manual_btns.iter().enumerate() {
        if rect_contains(*btn, x, y) {
            return Some(OrganConsoleAction::SelectManual(idx as u8));
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn push_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: crate::views::studio_theme::palette::Rgba8,
    stroke: crate::views::studio_theme::palette::Rgba8,
    text_color: crate::views::studio_theme::palette::Rgba8,
    font_size: f32,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: OrganConsoleThemeColors::draw2d(fill),
        stroke: OrganConsoleThemeColors::draw2d(stroke),
        stroke_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(rect, 5.0, 4.0),
        label,
        font_size,
        OrganConsoleThemeColors::draw2d(text_color),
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
