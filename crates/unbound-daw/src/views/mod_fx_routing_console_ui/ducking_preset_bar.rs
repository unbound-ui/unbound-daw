use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::mod_fx_routing_console_ui::color_section::push_param_bar;
use crate::views::mod_fx_routing_console_ui::copy::{
    COPY_BTN_BYPASS_OFF, COPY_BTN_BYPASS_ON, COPY_BTN_COPY_A_TO_B, COPY_BTN_DRY_WET_LOCK,
    COPY_BTN_DRY_WET_UNLOCK, COPY_BTN_NEXT_PRESET, COPY_BTN_PREV_PRESET, COPY_BTN_SLOT_A,
    COPY_BTN_SLOT_B, COPY_DUCK_DISABLED, COPY_DUCK_ENABLED, COPY_DUCK_EXTERNAL, COPY_DUCK_INTERNAL,
    COPY_METER_TITLE, COPY_PARAM_ATTACK, COPY_PARAM_MAX_DEPTH, COPY_PARAM_RATIO,
    COPY_PARAM_RELEASE, COPY_PARAM_THRESHOLD, COPY_PRESET_CATEGORIES, COPY_SECTION_DUCKING,
    format_db_zh, format_ducking_reduction_zh, format_ms_zh, format_preset_readout_zh,
    format_ratio_zh,
};
use crate::views::mod_fx_routing_console_ui::mod_routing_matrix::push_toggle_pill;
use crate::views::mod_fx_routing_console_ui::state::{
    MODFX_CONSOLE_PRESET_CATEGORIES, ModConsoleIntent, ModFxConsoleLayout,
    ModFxRoutingConsoleState, normalized_x_in_rect, rect_contains,
};
use crate::views::mod_fx_routing_console_ui::theme_bridge::ModFxThemeColors;

pub fn push_preset_ab_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ModFxRoutingConsoleState,
    layout: &ModFxConsoleLayout,
    colors: &ModFxThemeColors,
) {
    let bar = layout.preset_bar_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar,
        radii: [8.0; 4],
        fill: ModFxThemeColors::draw2d(colors.panel_bg),
        stroke: ModFxThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let active_cat = (state.preset_category_index as usize) % MODFX_CONSOLE_PRESET_CATEGORIES;
    for (idx, label) in COPY_PRESET_CATEGORIES.iter().enumerate() {
        push_toggle_pill(
            cmds,
            layout.category_pills[idx],
            label,
            idx == active_cat,
            colors.accent_primary,
            colors,
        );
    }

    push_toggle_pill(
        cmds,
        layout.slot_ab_btn,
        if state.active_slot_b {
            COPY_BTN_SLOT_B
        } else {
            COPY_BTN_SLOT_A
        },
        state.active_slot_b,
        colors.stage_accents[1],
        colors,
    );
    push_toggle_pill(
        cmds,
        layout.copy_a_to_b_btn,
        COPY_BTN_COPY_A_TO_B,
        false,
        colors.accent_primary,
        colors,
    );
    push_toggle_pill(
        cmds,
        layout.dry_wet_lock_btn,
        if state.dry_wet_locked {
            COPY_BTN_DRY_WET_LOCK
        } else {
            COPY_BTN_DRY_WET_UNLOCK
        },
        state.dry_wet_locked,
        colors.status_warning,
        colors,
    );
    push_toggle_pill(
        cmds,
        layout.bypass_btn,
        if state.bypassed {
            COPY_BTN_BYPASS_ON
        } else {
            COPY_BTN_BYPASS_OFF
        },
        state.bypassed,
        colors.status_danger,
        colors,
    );

    push_toggle_pill(
        cmds,
        layout.prev_preset_btn,
        COPY_BTN_PREV_PRESET,
        false,
        colors.accent_primary,
        colors,
    );
    push_toggle_pill(
        cmds,
        layout.next_preset_btn,
        COPY_BTN_NEXT_PRESET,
        false,
        colors.accent_primary,
        colors,
    );

    let lcd = layout.preset_lcd_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lcd,
        radii: [5.0; 4],
        fill: ModFxThemeColors::draw2d(colors.lcd_bg),
        stroke: ModFxThemeColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lcd.origin.x + 12.0,
            lcd.origin.y + 6.0,
            (lcd.size.x - 24.0).max(80.0),
            16.0,
        ),
        format_preset_readout_zh(state.preset_index, state.preset_category_index),
        11.0,
        ModFxThemeColors::draw2d(colors.lcd_digits),
    ));
}

pub fn push_ducking_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ModFxRoutingConsoleState,
    layout: &ModFxConsoleLayout,
    colors: &ModFxThemeColors,
) {
    let bar = layout.ducking_bar_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar,
        radii: [8.0; 4],
        fill: ModFxThemeColors::draw2d(colors.panel_bg),
        stroke: ModFxThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(bar.origin.x + 12.0, bar.origin.y + 12.0, 84.0, 18.0),
        COPY_SECTION_DUCKING,
        12.5,
        ModFxThemeColors::draw2d(colors.text_primary),
    ));

    push_toggle_pill(
        cmds,
        layout.duck_enable_btn,
        if state.ducking.enabled {
            COPY_DUCK_ENABLED
        } else {
            COPY_DUCK_DISABLED
        },
        state.ducking.enabled,
        colors.status_success,
        colors,
    );
    push_toggle_pill(
        cmds,
        layout.duck_sidechain_btn,
        if state.ducking.use_external_sidechain {
            COPY_DUCK_EXTERNAL
        } else {
            COPY_DUCK_INTERNAL
        },
        state.ducking.use_external_sidechain,
        colors.accent_primary,
        colors,
    );

    let gr_badge_w = 156.0_f32;
    let gr_badge = Rect::new(
        bar.origin.x + bar.size.x - 12.0 - gr_badge_w,
        bar.origin.y + 10.0,
        gr_badge_w,
        24.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: gr_badge,
        radii: [4.0; 4],
        fill: ModFxThemeColors::draw2d(colors.lcd_bg),
        stroke: ModFxThemeColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            gr_badge.origin.x + 8.0,
            gr_badge.origin.y + 4.0,
            gr_badge_w - 16.0,
            16.0,
        ),
        format_ducking_reduction_zh(state.ducking.live_reduction_db),
        10.5,
        ModFxThemeColors::draw2d(colors.lcd_digits),
    ));

    let duck_accent = if state.ducking.enabled {
        colors.status_warning
    } else {
        colors.text_disabled
    };
    let slider_specs = [
        (
            COPY_PARAM_THRESHOLD,
            ((state.ducking.threshold_db + 48.0) / 48.0).clamp(0.0, 1.0),
            format_db_zh(state.ducking.threshold_db),
        ),
        (
            COPY_PARAM_RATIO,
            ((state.ducking.ratio - 1.0) / 11.0).clamp(0.0, 1.0),
            format_ratio_zh(state.ducking.ratio),
        ),
        (
            COPY_PARAM_MAX_DEPTH,
            (state.ducking.max_depth_db / 24.0).clamp(0.0, 1.0),
            format_db_zh(-state.ducking.max_depth_db.abs()),
        ),
        (
            COPY_PARAM_ATTACK,
            ((state.ducking.attack_ms - 1.0) / 99.0).clamp(0.0, 1.0),
            format_ms_zh(state.ducking.attack_ms),
        ),
        (
            COPY_PARAM_RELEASE,
            ((state.ducking.release_ms - 20.0) / 980.0).clamp(0.0, 1.0),
            format_ms_zh(state.ducking.release_ms),
        ),
    ];

    for (idx, (label, norm, val_txt)) in slider_specs.into_iter().enumerate() {
        push_param_bar(
            cmds,
            layout.duck_sliders[idx],
            label,
            &val_txt,
            norm,
            duck_accent,
            colors,
        );
    }

    push_ducking_meter(cmds, state, layout.duck_meter_rect, colors);
}

fn push_ducking_meter(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ModFxRoutingConsoleState,
    rect: Rect,
    colors: &ModFxThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: ModFxThemeColors::draw2d(colors.canvas_bg),
        stroke: ModFxThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 6.0,
            (rect.size.x - 20.0).max(60.0),
            15.0,
        ),
        COPY_METER_TITLE,
        10.0,
        ModFxThemeColors::draw2d(colors.text_secondary),
    ));

    let track_x = rect.origin.x + 10.0;
    let track_w = (rect.size.x - 20.0).max(40.0);
    let track_y = rect.origin.y + 28.0;
    let track_h = 18.0_f32;
    let track_rect = Rect::new(track_x, track_y, track_w, track_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track_rect,
        radii: [4.0; 4],
        fill: ModFxThemeColors::draw2d(colors.meter_track_bg),
        stroke: ModFxThemeColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let red_norm = (state.ducking.live_reduction_db.abs() / 24.0).clamp(0.0, 1.0);
    let bar_w = (track_w - 2.0) * red_norm;
    if bar_w > 1.0 && state.ducking.enabled {
        let bar_color = if state.ducking.live_reduction_db.abs() >= 12.0 {
            colors.status_danger
        } else {
            colors.status_warning
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                track_x + track_w - 1.0 - bar_w,
                track_y + 1.0,
                bar_w,
                track_h - 2.0,
            ),
            radii: [3.0; 4],
            fill: ModFxThemeColors::draw2d(bar_color),
            stroke: ModFxThemeColors::draw2d(bar_color),
            stroke_width: 0.5,
            opacity: 1.0,
        });
    }

    let cap_norm = (state.ducking.max_depth_db.abs() / 24.0).clamp(0.0, 1.0);
    let cap_x = track_x + track_w * (1.0 - cap_norm);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cap_x, track_y - 2.0),
        end: Vec2::new(cap_x, track_y + track_h + 2.0),
        color: ModFxThemeColors::draw2d(colors.accent_primary),
        width: 1.8,
        opacity: 1.0,
    });

    let scale_y = (track_y + track_h + 6.0).min(rect.origin.y + rect.size.y - 16.0);
    let ticks = ["-24", "-18", "-12", "-6", "0"];
    let step = track_w / 4.0;
    for (idx, label) in ticks.iter().enumerate() {
        let tx = (track_x + (idx as f32) * step - 8.0)
            .clamp(rect.origin.x + 6.0, rect.origin.x + rect.size.x - 28.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(tx, scale_y, 26.0, 14.0),
            *label,
            9.0,
            ModFxThemeColors::draw2d(colors.text_secondary),
        ));
    }
}

#[must_use]
pub fn hit_test_preset_ab_bar(
    layout: &ModFxConsoleLayout,
    x: f32,
    y: f32,
) -> Option<ModConsoleIntent> {
    for (idx, pill) in layout.category_pills.iter().enumerate() {
        if rect_contains(*pill, x, y) {
            return Some(ModConsoleIntent::SelectPresetCategory(idx as u8));
        }
    }
    if rect_contains(layout.prev_preset_btn, x, y) {
        return Some(ModConsoleIntent::StepPreset(-1));
    }
    if rect_contains(layout.next_preset_btn, x, y) {
        return Some(ModConsoleIntent::StepPreset(1));
    }
    if rect_contains(layout.slot_ab_btn, x, y) {
        return Some(ModConsoleIntent::ToggleSlotAb);
    }
    if rect_contains(layout.copy_a_to_b_btn, x, y) {
        return Some(ModConsoleIntent::CopySlotAToB);
    }
    if rect_contains(layout.dry_wet_lock_btn, x, y) {
        return Some(ModConsoleIntent::ToggleDryWetLock);
    }
    if rect_contains(layout.bypass_btn, x, y) {
        return Some(ModConsoleIntent::ToggleBypass);
    }
    None
}

#[must_use]
pub fn hit_test_ducking_bar(
    layout: &ModFxConsoleLayout,
    x: f32,
    y: f32,
) -> Option<ModConsoleIntent> {
    if rect_contains(layout.duck_enable_btn, x, y) {
        return Some(ModConsoleIntent::ToggleDuckingEnabled);
    }
    if rect_contains(layout.duck_sidechain_btn, x, y) {
        return Some(ModConsoleIntent::ToggleDuckingExternalSidechain);
    }
    for (idx, slider) in layout.duck_sliders.iter().enumerate() {
        if rect_contains(*slider, x, y) {
            let t = normalized_x_in_rect(*slider, x);
            let intent = match idx {
                0 => ModConsoleIntent::SetDuckingThresholdDb(-48.0 + t * 48.0),
                1 => ModConsoleIntent::SetDuckingRatio(1.0 + t * 11.0),
                2 => ModConsoleIntent::SetDuckingMaxDepthDb(t * 24.0),
                3 => ModConsoleIntent::SetDuckingAttackMs(1.0 + t * 99.0),
                _ => ModConsoleIntent::SetDuckingReleaseMs(20.0 + t * 980.0),
            };
            return Some(intent);
        }
    }
    None
}
