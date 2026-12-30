use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::reverb_decay_console_ui::copy::{
    COPY_BINAURAL_OFF, COPY_BINAURAL_ON, COPY_BTN_COPY_SLOT, COPY_BTN_NEXT_PRESET,
    COPY_BTN_PREV_PRESET, COPY_BTN_RESET_PRESET, COPY_LOCK_DRY_WET_OFF, COPY_LOCK_DRY_WET_ON,
    COPY_PANEL_TITLE, COPY_SLOT_A, COPY_SLOT_B, format_preset_index,
};
use crate::views::reverb_decay_console_ui::state::{
    BUILTIN_PRESET_COUNT, CompareSlot, ReverbDecayConsoleAction, ReverbDecayConsoleLayoutMetrics,
    ReverbDecayConsoleState,
};
use crate::views::reverb_decay_console_ui::theme_bridge::ReverbDecayConsoleColors;
use crate::views::studio_theme::palette::Rgba8;

fn rect_contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

fn push_pill(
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
        fill: ReverbDecayConsoleColors::draw2d(fill),
        stroke: ReverbDecayConsoleColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + ((rect.size.y - font_size) * 0.40).max(2.0),
            (rect.size.x - 10.0).max(12.0),
            font_size + 5.0,
        ),
        label,
        font_size,
        ReverbDecayConsoleColors::draw2d(text_color),
    ));
}

pub fn render_preset_bar(
    state: &ReverbDecayConsoleState,
    layout: &ReverbDecayConsoleLayoutMetrics,
    colors: &ReverbDecayConsoleColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let rect = layout.preset_bar_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: ReverbDecayConsoleColors::draw2d(colors.panel_bg),
        stroke: ReverbDecayConsoleColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 18.0, 176.0, 22.0),
        COPY_PANEL_TITLE,
        14.0,
        ReverbDecayConsoleColors::draw2d(colors.text_primary),
    ));

    push_pill(
        cmds,
        layout.prev_preset_rect,
        COPY_BTN_PREV_PRESET,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        11.5,
    );

    let preset_idx = state.active_snapshot().preset_index;
    let preset_label = format!(
        "{} {}",
        format_preset_index(preset_idx, BUILTIN_PRESET_COUNT),
        state.active_preset().display_name
    );
    push_pill(
        cmds,
        layout.preset_pill_rect,
        &preset_label,
        colors.lcd_bg,
        colors.lcd_border,
        colors.lcd_digits,
        12.0,
    );

    push_pill(
        cmds,
        layout.next_preset_rect,
        COPY_BTN_NEXT_PRESET,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        11.5,
    );

    let slot_a_active = state.active_slot == CompareSlot::SlotA;
    push_pill(
        cmds,
        layout.slot_a_rect,
        COPY_SLOT_A,
        if slot_a_active {
            colors.accent_primary
        } else {
            colors.card_bg
        },
        if slot_a_active {
            colors.selection_border
        } else {
            colors.control_border
        },
        if slot_a_active {
            colors.text_on_accent
        } else {
            colors.text_primary
        },
        11.5,
    );

    let slot_b_active = state.active_slot == CompareSlot::SlotB;
    push_pill(
        cmds,
        layout.slot_b_rect,
        COPY_SLOT_B,
        if slot_b_active {
            colors.accent_primary
        } else {
            colors.card_bg
        },
        if slot_b_active {
            colors.selection_border
        } else {
            colors.control_border
        },
        if slot_b_active {
            colors.text_on_accent
        } else {
            colors.text_primary
        },
        11.5,
    );

    push_pill(
        cmds,
        layout.copy_slot_rect,
        COPY_BTN_COPY_SLOT,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        11.5,
    );

    push_pill(
        cmds,
        layout.lock_dry_wet_rect,
        if state.lock_dry_wet {
            COPY_LOCK_DRY_WET_ON
        } else {
            COPY_LOCK_DRY_WET_OFF
        },
        if state.lock_dry_wet {
            colors.selection_fill
        } else {
            colors.card_bg
        },
        if state.lock_dry_wet {
            colors.selection_border
        } else {
            colors.control_border
        },
        colors.text_primary,
        11.0,
    );

    push_pill(
        cmds,
        layout.binaural_rect,
        if state.binaural_monitor {
            COPY_BINAURAL_ON
        } else {
            COPY_BINAURAL_OFF
        },
        if state.binaural_monitor {
            colors.selection_fill
        } else {
            colors.card_bg
        },
        if state.binaural_monitor {
            colors.selection_border
        } else {
            colors.control_border
        },
        colors.text_primary,
        11.0,
    );

    push_pill(
        cmds,
        layout.reset_preset_rect,
        COPY_BTN_RESET_PRESET,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        11.5,
    );

    cmds.len().saturating_sub(start_len)
}

#[must_use]
pub fn hit_test_preset_bar(
    layout: &ReverbDecayConsoleLayoutMetrics,
    point: Vec2,
) -> Option<ReverbDecayConsoleAction> {
    if rect_contains(layout.prev_preset_rect, point) {
        return Some(ReverbDecayConsoleAction::PrevPreset);
    }
    if rect_contains(layout.next_preset_rect, point)
        || rect_contains(layout.preset_pill_rect, point)
    {
        return Some(ReverbDecayConsoleAction::NextPreset);
    }
    if rect_contains(layout.slot_a_rect, point) {
        return Some(ReverbDecayConsoleAction::SelectCompareSlot(
            CompareSlot::SlotA,
        ));
    }
    if rect_contains(layout.slot_b_rect, point) {
        return Some(ReverbDecayConsoleAction::SelectCompareSlot(
            CompareSlot::SlotB,
        ));
    }
    if rect_contains(layout.copy_slot_rect, point) {
        return Some(ReverbDecayConsoleAction::CopyActiveToOtherSlot);
    }
    if rect_contains(layout.lock_dry_wet_rect, point) {
        return Some(ReverbDecayConsoleAction::ToggleLockDryWet);
    }
    if rect_contains(layout.binaural_rect, point) {
        return Some(ReverbDecayConsoleAction::ToggleBinauralMonitor);
    }
    if rect_contains(layout.reset_preset_rect, point) {
        return Some(ReverbDecayConsoleAction::ResetActivePresetDefaults);
    }
    None
}
