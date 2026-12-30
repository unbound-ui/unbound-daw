use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::vocoder_carrier_console_ui::copy::{
    COPY_BAND_LABEL, COPY_CONSOLE_TITLE, COPY_COPY_SLOT, COPY_MODE_LABEL, COPY_NEXT_PRESET,
    COPY_PREV_PRESET, COPY_SLOT_A, COPY_SLOT_B, band_preset_name_zh, category_name_zh,
    engine_mode_name_zh, format_preset_readout_zh, theme_name_zh,
};
use crate::views::vocoder_carrier_console_ui::state::{
    CONSOLE_BAND_PRESET_COUNT, CONSOLE_CATEGORY_COUNT, CONSOLE_MODE_COUNT, CONSOLE_PRESET_COUNT,
    VocoderConsoleAction, VocoderConsoleLayout, VocoderConsoleViewState, rect_contains,
};
use crate::views::vocoder_carrier_console_ui::theme_bridge::VocoderConsoleThemeColors;

pub const PRESET_MODE_BAR_MAX_PRIMITIVES: usize = 280;

pub fn push_preset_mode_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocoderConsoleViewState,
    layout: &VocoderConsoleLayout,
    colors: &VocoderConsoleThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.preset_bar_rect,
        radii: [8.0; 4],
        fill: VocoderConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: VocoderConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.title_rect,
        radii: [5.0; 4],
        fill: VocoderConsoleThemeColors::draw2d(colors.card_bg),
        stroke: VocoderConsoleThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.title_rect, 7.0, 4.0),
        COPY_CONSOLE_TITLE,
        10.5,
        VocoderConsoleThemeColors::draw2d(colors.text_primary),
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
        push_button(
            cmds,
            *pill,
            category_name_zh(idx as u8),
            fill,
            stroke,
            text_color,
            10.0,
        );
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
        fill: VocoderConsoleThemeColors::draw2d(colors.lcd_bg),
        stroke: VocoderConsoleThemeColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.preset_lcd_rect, 7.0, 4.0),
        format_preset_readout_zh(state.active_preset_id, &state.active_preset_name_zh),
        10.5,
        VocoderConsoleThemeColors::draw2d(colors.lcd_digits),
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

    push_button(
        cmds,
        layout.theme_badge_rect,
        theme_name_zh(colors.theme_id),
        colors.accent_primary,
        colors.focus_ring,
        colors.best_readable_text_on(colors.accent_primary),
        10.0,
    );

    let div_y = layout.title_rect.origin.y + layout.title_rect.size.y + 2.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(layout.preset_bar_rect.origin.x + 8.0, div_y),
        end: Vec2::new(
            layout.preset_bar_rect.origin.x + layout.preset_bar_rect.size.x - 8.0,
            div_y,
        ),
        color: VocoderConsoleThemeColors::draw2d(colors.divider),
        width: 0.8,
        opacity: 0.75,
    });

    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.mode_label_rect, 2.0, 4.0),
        COPY_MODE_LABEL,
        10.0,
        VocoderConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    let active_mode = (state.active_mode_index as usize) % CONSOLE_MODE_COUNT;
    for (idx, btn) in layout.mode_btns.iter().enumerate() {
        let selected = idx == active_mode;
        let accent = colors.mode_accents[idx];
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
        let text_color = colors.best_readable_text_on(fill);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: *btn,
            radii: [5.0; 4],
            fill: VocoderConsoleThemeColors::draw2d(fill),
            stroke: VocoderConsoleThemeColors::draw2d(stroke),
            stroke_width: if selected { 1.5 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                btn.origin.x + 4.0,
                btn.origin.y + 4.0,
                4.0,
                (btn.size.y - 8.0).max(8.0),
            ),
            radii: [2.0; 4],
            fill: VocoderConsoleThemeColors::draw2d(accent),
            stroke: VocoderConsoleThemeColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 12.0,
                btn.origin.y + 4.0,
                (btn.size.x - 16.0).max(20.0),
                (btn.size.y - 8.0).max(12.0),
            ),
            engine_mode_name_zh(idx as u8),
            10.5,
            VocoderConsoleThemeColors::draw2d(text_color),
        ));
    }

    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.band_label_rect, 2.0, 4.0),
        COPY_BAND_LABEL,
        10.0,
        VocoderConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    let active_band = (state.active_band_preset_index as usize) % CONSOLE_BAND_PRESET_COUNT;
    for (idx, btn) in layout.band_btns.iter().enumerate() {
        let selected = idx == active_band;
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
            *btn,
            band_preset_name_zh(idx as u8),
            fill,
            stroke,
            text_color,
            10.5,
        );
    }
}

#[must_use]
pub fn hit_test_preset_mode_bar(
    state: &VocoderConsoleViewState,
    layout: &VocoderConsoleLayout,
    x: f32,
    y: f32,
) -> Option<VocoderConsoleAction> {
    for (idx, pill) in layout.category_pills.iter().enumerate() {
        if rect_contains(*pill, x, y) {
            return Some(VocoderConsoleAction::SelectCategory(idx as u8));
        }
    }
    if rect_contains(layout.prev_preset_btn, x, y) {
        return Some(VocoderConsoleAction::StepPreset(-1));
    }
    if rect_contains(layout.preset_lcd_rect, x, y) {
        let next = ((state.active_preset_id as usize + 1) % CONSOLE_PRESET_COUNT) as u16;
        return Some(VocoderConsoleAction::SelectPreset(next));
    }
    if rect_contains(layout.next_preset_btn, x, y) {
        return Some(VocoderConsoleAction::StepPreset(1));
    }
    if rect_contains(layout.slot_a_btn, x, y) {
        return Some(VocoderConsoleAction::SwitchAbSlot(0));
    }
    if rect_contains(layout.slot_b_btn, x, y) {
        return Some(VocoderConsoleAction::SwitchAbSlot(1));
    }
    if rect_contains(layout.copy_slot_btn, x, y) {
        return Some(VocoderConsoleAction::CopyActiveSlotToOther);
    }
    for (idx, btn) in layout.mode_btns.iter().enumerate() {
        if rect_contains(*btn, x, y) {
            return Some(VocoderConsoleAction::SetEngineMode(idx as u8));
        }
    }
    for (idx, btn) in layout.band_btns.iter().enumerate() {
        if rect_contains(*btn, x, y) {
            return Some(VocoderConsoleAction::SetBandCountPreset(idx as u8));
        }
    }
    None
}

fn push_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
    font_size: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: VocoderConsoleThemeColors::draw2d(fill),
        stroke: VocoderConsoleThemeColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(rect, 5.0, 4.0),
        label,
        font_size,
        VocoderConsoleThemeColors::draw2d(text_color),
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
