use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::epno_voicing_console_ui::copy::{
    COPY_AUDITION_ACTIVE, COPY_AUDITION_KEY, COPY_CONSOLE_TITLE, COPY_COPY_SLOT, COPY_NEXT_PRESET,
    COPY_PICKUP_SECTION, COPY_PREV_PRESET, COPY_SLOT_A, COPY_SLOT_B, COPY_SUSTAIN_OFF,
    COPY_SUSTAIN_ON, COPY_TREMOLO_SECTION, category_name_zh, format_preset_readout_zh,
    model_name_zh, pickup_switch_name_zh, theme_name_zh, tremolo_mode_name_zh,
};
use crate::views::epno_voicing_console_ui::state::{
    EPNO_CATEGORY_COUNT, EpnoAbSlot, EpnoConsoleIntent, EpnoConsoleLayout, EpnoConsoleState,
    EpnoModelKind, EpnoPickupSwitchMode, EpnoTremoloMode, rect_contains,
};
use crate::views::epno_voicing_console_ui::theme_bridge::EpnoConsoleThemeColors;
use crate::views::studio_theme::palette::Rgba8;

pub const MODEL_PRESET_BAR_MAX_PRIMITIVES: usize = 280;
pub const SWITCH_TREMOLO_BAR_MAX_PRIMITIVES: usize = 320;

pub fn push_model_and_preset_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &EpnoConsoleState,
    layout: &EpnoConsoleLayout,
    colors: &EpnoConsoleThemeColors,
) {
    let active = state.active();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.top_panel_rect,
        radii: [8.0; 4],
        fill: EpnoConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: EpnoConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.title_rect,
        radii: [5.0; 4],
        fill: EpnoConsoleThemeColors::draw2d(colors.card_bg),
        stroke: EpnoConsoleThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.title_rect, 8.0, 6.0),
        COPY_CONSOLE_TITLE,
        11.5,
        EpnoConsoleThemeColors::draw2d(colors.text_primary),
    ));

    for (idx, model) in EpnoModelKind::ALL.iter().enumerate() {
        let btn = layout.model_btns[idx];
        let selected = active.model == *model;
        let accent = colors.model_accents[idx];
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

        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn,
            radii: [6.0; 4],
            fill: EpnoConsoleThemeColors::draw2d(fill),
            stroke: EpnoConsoleThemeColors::draw2d(stroke),
            stroke_width: if selected { 1.8 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(btn.origin.x + 12.0, btn.origin.y + btn.size.y * 0.5),
            radius: 3.5,
            fill: EpnoConsoleThemeColors::draw2d(if selected {
                accent
            } else {
                colors.meter_track_bg
            }),
            stroke: EpnoConsoleThemeColors::draw2d(colors.border_strong),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 21.0,
                btn.origin.y + 6.0,
                (btn.size.x - 27.0).max(24.0),
                (btn.size.y - 12.0).max(12.0),
            ),
            model_name_zh(*model),
            11.0,
            EpnoConsoleThemeColors::draw2d(text_color),
        ));
    }

    push_button(
        cmds,
        layout.theme_badge_rect,
        theme_name_zh(colors.theme_id),
        colors.accent_primary,
        colors.focus_ring,
        colors.best_readable_text_on(colors.accent_primary),
        10.5,
    );

    let active_cat = active.active_category % EPNO_CATEGORY_COUNT;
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
            category_name_zh(idx),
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
        fill: EpnoConsoleThemeColors::draw2d(colors.lcd_bg),
        stroke: EpnoConsoleThemeColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.preset_lcd_rect, 8.0, 6.0),
        format_preset_readout_zh(active.active_preset_index),
        10.5,
        EpnoConsoleThemeColors::draw2d(colors.lcd_digits),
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

    let slot_a_active = state.active_slot == EpnoAbSlot::SlotA;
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
}

pub fn push_pickup_and_tremolo_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &EpnoConsoleState,
    layout: &EpnoConsoleLayout,
    colors: &EpnoConsoleThemeColors,
) {
    let active = state.active();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.mid_panel_rect,
        radii: [8.0; 4],
        fill: EpnoConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: EpnoConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.pickup_label_rect, 2.0, 9.0),
        COPY_PICKUP_SECTION,
        10.5,
        EpnoConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    for (idx, mode) in EpnoPickupSwitchMode::ALL.iter().enumerate() {
        let btn = layout.pickup_btns[idx];
        let selected = active.pickup_switch == *mode;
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
            btn,
            pickup_switch_name_zh(*mode),
            fill,
            stroke,
            text_color,
            10.5,
        );
    }

    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.tremolo_label_rect, 2.0, 9.0),
        COPY_TREMOLO_SECTION,
        10.5,
        EpnoConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    for (idx, mode) in EpnoTremoloMode::ALL.iter().enumerate() {
        let btn = layout.tremolo_btns[idx];
        let selected = active.tremolo_mode == *mode;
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
            btn,
            tremolo_mode_name_zh(*mode),
            fill,
            stroke,
            text_color,
            10.5,
        );
    }

    let sustain_fill = if active.sustain_pedal_down {
        colors.status_success
    } else {
        colors.card_bg
    };
    let sustain_stroke = if active.sustain_pedal_down {
        colors.focus_ring
    } else {
        colors.control_border
    };
    let sustain_text = if active.sustain_pedal_down {
        colors.best_readable_text_on(sustain_fill)
    } else {
        colors.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.sustain_btn,
        radii: [6.0; 4],
        fill: EpnoConsoleThemeColors::draw2d(sustain_fill),
        stroke: EpnoConsoleThemeColors::draw2d(sustain_stroke),
        stroke_width: if active.sustain_pedal_down { 1.4 } else { 0.9 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            layout.sustain_btn.origin.x + 12.0,
            layout.sustain_btn.origin.y + layout.sustain_btn.size.y * 0.5,
        ),
        radius: 4.0,
        fill: EpnoConsoleThemeColors::draw2d(if active.sustain_pedal_down {
            sustain_text
        } else {
            colors.meter_track_bg
        }),
        stroke: EpnoConsoleThemeColors::draw2d(colors.border_strong),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.sustain_btn.origin.x + 21.0,
            layout.sustain_btn.origin.y + 8.0,
            (layout.sustain_btn.size.x - 27.0).max(24.0),
            (layout.sustain_btn.size.y - 16.0).max(12.0),
        ),
        if active.sustain_pedal_down {
            COPY_SUSTAIN_ON
        } else {
            COPY_SUSTAIN_OFF
        },
        10.0,
        EpnoConsoleThemeColors::draw2d(sustain_text),
    ));

    let audition_fill = if state.audition_active {
        colors.status_warning
    } else {
        colors.overlay_bg
    };
    let audition_stroke = if state.audition_active {
        colors.focus_ring
    } else {
        colors.border_strong
    };
    let audition_text = if state.audition_active {
        colors.best_readable_text_on(audition_fill)
    } else {
        colors.text_primary
    };
    push_button(
        cmds,
        layout.audition_btn,
        if state.audition_active {
            COPY_AUDITION_ACTIVE
        } else {
            COPY_AUDITION_KEY
        },
        audition_fill,
        audition_stroke,
        audition_text,
        10.0,
    );
}

#[must_use]
pub fn hit_test_top_and_middle_bars(
    state: &EpnoConsoleState,
    layout: &EpnoConsoleLayout,
    x: f32,
    y: f32,
) -> Option<EpnoConsoleIntent> {
    for (idx, btn) in layout.model_btns.iter().enumerate() {
        if rect_contains(*btn, x, y) {
            return Some(EpnoConsoleIntent::SelectModel(EpnoModelKind::from_index(
                idx,
            )));
        }
    }
    for (idx, pill) in layout.category_pills.iter().enumerate() {
        if rect_contains(*pill, x, y) {
            return Some(EpnoConsoleIntent::SelectCategory(idx));
        }
    }
    if rect_contains(layout.prev_preset_btn, x, y) {
        return Some(EpnoConsoleIntent::StepPreset(-1));
    }
    if rect_contains(layout.next_preset_btn, x, y) {
        return Some(EpnoConsoleIntent::StepPreset(1));
    }
    if rect_contains(layout.slot_a_btn, x, y) {
        return Some(EpnoConsoleIntent::SwitchAbSlot(EpnoAbSlot::SlotA));
    }
    if rect_contains(layout.slot_b_btn, x, y) {
        return Some(EpnoConsoleIntent::SwitchAbSlot(EpnoAbSlot::SlotB));
    }
    if rect_contains(layout.copy_slot_btn, x, y) {
        return Some(EpnoConsoleIntent::CopyActiveSlotToOther);
    }
    for (idx, btn) in layout.pickup_btns.iter().enumerate() {
        if rect_contains(*btn, x, y) {
            return Some(EpnoConsoleIntent::SelectPickupSwitch(
                EpnoPickupSwitchMode::from_index(idx),
            ));
        }
    }
    for (idx, btn) in layout.tremolo_btns.iter().enumerate() {
        if rect_contains(*btn, x, y) {
            return Some(EpnoConsoleIntent::SelectTremoloMode(
                EpnoTremoloMode::from_index(idx),
            ));
        }
    }
    if rect_contains(layout.sustain_btn, x, y) {
        return Some(EpnoConsoleIntent::ToggleSustainPedal);
    }
    if rect_contains(layout.audition_btn, x, y) {
        return Some(EpnoConsoleIntent::TriggerAuditionNote(state.audition_note));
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
        fill: EpnoConsoleThemeColors::draw2d(fill),
        stroke: EpnoConsoleThemeColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(rect, 6.0, 6.0),
        label,
        font_size,
        EpnoConsoleThemeColors::draw2d(text_color),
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
