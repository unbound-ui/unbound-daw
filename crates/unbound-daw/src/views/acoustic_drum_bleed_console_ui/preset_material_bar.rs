use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::acoustic_drum_bleed_console_ui::copy::{
    COPY_CONSOLE_TITLE, COPY_COPY_SLOT, COPY_MATERIAL_LABEL, COPY_NEXT_PRESET, COPY_PREV_PRESET,
    COPY_SLOT_A, COPY_SLOT_B, category_name_zh, format_preset_readout_zh, shell_material_name_zh,
    shell_material_subtitle_zh, theme_name_zh,
};
use crate::views::acoustic_drum_bleed_console_ui::state::{
    ACDRUM_CONSOLE_CATEGORY_COUNT, AcousticDrumConsoleHit, AcousticDrumConsoleLayout,
    AcousticDrumConsoleViewState, ConsoleAbSlot, DrumShellMaterial, rect_contains,
};
use crate::views::acoustic_drum_bleed_console_ui::theme_bridge::AcousticDrumConsoleThemeColors;

pub const PRESET_MATERIAL_BAR_MAX_PRIMITIVES: usize = 260;

pub fn push_preset_material_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticDrumConsoleViewState,
    layout: &AcousticDrumConsoleLayout,
    colors: &AcousticDrumConsoleThemeColors,
) {
    let border_panel = colors.high_contrast_border_on(colors.panel_bg);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.preset_bar_rect,
        radii: [8.0; 4],
        fill: AcousticDrumConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: AcousticDrumConsoleThemeColors::draw2d(border_panel),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.title_rect,
        radii: [5.0; 4],
        fill: AcousticDrumConsoleThemeColors::draw2d(colors.card_bg),
        stroke: AcousticDrumConsoleThemeColors::draw2d(
            colors.high_contrast_border_on(colors.card_bg),
        ),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.title_rect, 8.0, 5.0),
        COPY_CONSOLE_TITLE,
        11.0,
        AcousticDrumConsoleThemeColors::draw2d(colors.text_primary),
    ));

    let active_cat = (state.active_category_index as usize) % ACDRUM_CONSOLE_CATEGORY_COUNT;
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
            border_panel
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
            if selected { 1.4 } else { 1.0 },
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
        1.2,
    );

    push_button(
        cmds,
        layout.prev_preset_btn,
        COPY_PREV_PRESET,
        colors.card_bg,
        border_panel,
        colors.text_primary,
        10.0,
        1.0,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.preset_lcd_rect,
        radii: [5.0; 4],
        fill: AcousticDrumConsoleThemeColors::draw2d(colors.lcd_bg),
        stroke: AcousticDrumConsoleThemeColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.preset_lcd_rect, 10.0, 5.0),
        format_preset_readout_zh(state.active_preset_id),
        10.5,
        AcousticDrumConsoleThemeColors::draw2d(colors.lcd_digits),
    ));

    push_button(
        cmds,
        layout.next_preset_btn,
        COPY_NEXT_PRESET,
        colors.card_bg,
        border_panel,
        colors.text_primary,
        10.0,
        1.0,
    );

    let slot_a_active = state.active_slot == ConsoleAbSlot::SlotA;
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
            border_panel
        },
        if slot_a_active {
            colors.best_readable_text_on(slot_a_fill)
        } else {
            colors.text_primary
        },
        10.0,
        if slot_a_active { 1.4 } else { 1.0 },
    );
    push_button(
        cmds,
        layout.slot_b_btn,
        COPY_SLOT_B,
        slot_b_fill,
        if !slot_a_active {
            colors.focus_ring
        } else {
            border_panel
        },
        if !slot_a_active {
            colors.best_readable_text_on(slot_b_fill)
        } else {
            colors.text_primary
        },
        10.0,
        if !slot_a_active { 1.4 } else { 1.0 },
    );
    push_button(
        cmds,
        layout.copy_slot_btn,
        COPY_COPY_SLOT,
        colors.overlay_bg,
        border_panel,
        colors.text_primary,
        10.0,
        1.0,
    );

    cmds.push(Draw2dCommand::text(
        inset_text_rect(layout.material_label_rect, 4.0, 9.0),
        COPY_MATERIAL_LABEL,
        10.5,
        AcousticDrumConsoleThemeColors::draw2d(colors.text_primary),
    ));

    for (idx, material) in DrumShellMaterial::ALL.iter().enumerate() {
        let pill = layout.material_pills[idx];
        let selected = state.shell_material == *material;
        let accent = colors.material_accents[idx];
        let fill = if selected {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let stroke = if selected {
            colors.focus_ring
        } else {
            border_panel
        };
        let title_color = if selected {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        let sub_color = if selected {
            title_color
        } else {
            colors.text_secondary
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill,
            radii: [6.0; 4],
            fill: AcousticDrumConsoleThemeColors::draw2d(fill),
            stroke: AcousticDrumConsoleThemeColors::draw2d(stroke),
            stroke_width: if selected { 1.6 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(pill.origin.x + 12.0, pill.origin.y + pill.size.y * 0.5),
            radius: 4.0,
            fill: AcousticDrumConsoleThemeColors::draw2d(if selected {
                title_color
            } else {
                accent
            }),
            stroke: AcousticDrumConsoleThemeColors::draw2d(stroke),
            stroke_width: 0.6,
            opacity: 1.0,
        });
        let label = format!(
            "{} · {}",
            shell_material_name_zh(*material),
            shell_material_subtitle_zh(*material)
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pill.origin.x + 22.0,
                pill.origin.y + 8.0,
                (pill.size.x - 28.0).max(24.0),
                (pill.size.y - 14.0).max(12.0),
            ),
            label,
            10.0,
            AcousticDrumConsoleThemeColors::draw2d(if selected { title_color } else { sub_color }),
        ));
    }
}

#[must_use]
pub fn hit_test_preset_material_bar(
    layout: &AcousticDrumConsoleLayout,
    point: Vec2,
) -> Option<AcousticDrumConsoleHit> {
    for (idx, pill) in layout.category_pills.iter().enumerate() {
        if rect_contains(*pill, point) {
            return Some(AcousticDrumConsoleHit::SelectCategory(idx as u8));
        }
    }
    if rect_contains(layout.prev_preset_btn, point) {
        return Some(AcousticDrumConsoleHit::PrevPreset);
    }
    if rect_contains(layout.next_preset_btn, point) {
        return Some(AcousticDrumConsoleHit::NextPreset);
    }
    if rect_contains(layout.slot_a_btn, point) {
        return Some(AcousticDrumConsoleHit::SwitchAbSlot(ConsoleAbSlot::SlotA));
    }
    if rect_contains(layout.slot_b_btn, point) {
        return Some(AcousticDrumConsoleHit::SwitchAbSlot(ConsoleAbSlot::SlotB));
    }
    if rect_contains(layout.copy_slot_btn, point) {
        return Some(AcousticDrumConsoleHit::CopyActiveSlotToOther);
    }
    for (idx, material) in DrumShellMaterial::ALL.iter().enumerate() {
        if rect_contains(layout.material_pills[idx], point) {
            return Some(AcousticDrumConsoleHit::SelectShellMaterial(*material));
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
        fill: AcousticDrumConsoleThemeColors::draw2d(fill),
        stroke: AcousticDrumConsoleThemeColors::draw2d(stroke),
        stroke_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        inset_text_rect(rect, 6.0, 5.0),
        label,
        font_size,
        AcousticDrumConsoleThemeColors::draw2d(text_color),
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
