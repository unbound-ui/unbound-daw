use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_trigger_mixer_ui::copy::{
    COPY_BTN_MUTE, COPY_BTN_SOLO, COPY_LABEL_ENABLE_OFF, COPY_LABEL_ENABLE_ON,
    COPY_LABEL_FINE_DELAY, COPY_LABEL_TUNE, COPY_SECTION_STRIPS, COPY_SECTION_STRIPS_HINT,
    format_envelope_summary, format_fine_delay_samples, format_gain_db, format_pan_label,
    format_tune_semitones,
};
use crate::views::drum_trigger_mixer_ui::state::{
    DrumTriggerMixerState, DrumTriggerSlotVm, MAX_MIXER_SLOTS, SLOT_STRIPS_MAX_PRIMITIVES,
};
use crate::views::drum_trigger_mixer_ui::theme_bridge::DrumTriggerMixerColors;

fn push_toggle_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    active_color: crate::views::studio_theme::palette::Rgba8,
    colors: &DrumTriggerMixerColors,
) {
    let (fill, stroke, text_color) = if active {
        (active_color, active_color, colors.card_bg)
    } else {
        (colors.card_bg, colors.control_border, colors.text_primary)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: DrumTriggerMixerColors::draw2d(fill),
        stroke: DrumTriggerMixerColors::draw2d(stroke),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + (rect.size.x * 0.28).max(4.0),
            rect.origin.y + 4.0,
            rect.size.x - 6.0,
            14.0,
        ),
        label,
        10.0,
        DrumTriggerMixerColors::draw2d(text_color),
    ));
}

fn push_single_slot_strip(
    slot: &DrumTriggerSlotVm,
    selected: bool,
    rect: Rect,
    colors: &DrumTriggerMixerColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let accent = if slot.enabled {
        colors.slot_accent(slot.slot_index)
    } else {
        colors.text_disabled
    };
    let card_fill = if selected {
        colors.overlay_bg
    } else {
        colors.card_bg
    };
    let card_border = if selected {
        colors.selection_border
    } else {
        colors.border_subtle
    };
    let border_w = if selected { 1.8 } else { 1.0 };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: DrumTriggerMixerColors::draw2d(card_fill),
        stroke: DrumTriggerMixerColors::draw2d(card_border),
        stroke_width: border_w,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            rect.origin.x + 1.0,
            rect.origin.y + 1.0,
            rect.size.x - 2.0,
            4.0,
        ),
        radii: [4.0, 4.0, 0.0, 0.0],
        fill: DrumTriggerMixerColors::draw2d(accent),
        stroke: DrumTriggerMixerColors::draw2d(accent),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let title = format!("{} {}", slot.slot_index + 1, slot.name_zh);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 7.0,
            rect.origin.y + 10.0,
            rect.size.x - 30.0,
            16.0,
        ),
        &title,
        10.5,
        DrumTriggerMixerColors::draw2d(if slot.enabled {
            colors.text_primary
        } else {
            colors.text_disabled
        }),
    ));

    let peak = if slot.hit_peak_norm.is_finite() {
        slot.hit_peak_norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let led_color = if !slot.enabled || slot.mute {
        colors.meter_off
    } else if peak >= 0.92 {
        colors.meter_clip
    } else if peak >= 0.72 {
        colors.meter_yellow
    } else if peak >= 0.15 {
        colors.meter_green
    } else {
        colors.meter_off
    };
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + rect.size.x - 13.0, rect.origin.y + 17.0),
        radius: 4.5,
        fill: DrumTriggerMixerColors::draw2d(led_color),
        stroke: DrumTriggerMixerColors::draw2d(colors.border_strong),
        stroke_width: 0.7,
        opacity: 1.0,
    });

    let enable_text = if slot.enabled {
        COPY_LABEL_ENABLE_ON
    } else {
        COPY_LABEL_ENABLE_OFF
    };
    let enable_color = if slot.enabled {
        colors.status_success
    } else {
        colors.text_disabled
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 7.0, rect.origin.y + 27.0, 44.0, 13.0),
        enable_text,
        9.5,
        DrumTriggerMixerColors::draw2d(enable_color),
    ));

    let db_text = format_gain_db(slot.gain_db);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 56.0,
            rect.origin.y + 27.0,
            50.0,
            13.0,
        ),
        &db_text,
        9.5,
        DrumTriggerMixerColors::draw2d(colors.text_primary),
    ));

    let footer_reserved = 104.0;
    let fader_top = rect.origin.y + 44.0;
    let fader_h = (rect.size.y - 44.0 - footer_reserved).max(56.0);
    let fader_x = rect.origin.x + rect.size.x * 0.34;
    let meter_x = rect.origin.x + rect.size.x * 0.62;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(fader_x, fader_top, 7.0, fader_h),
        radii: [3.5; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.meter_track),
        stroke: DrumTriggerMixerColors::draw2d(colors.control_border),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let gain_norm = slot.gain_norm();
    let gain_fill_h = (fader_h * gain_norm).max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(fader_x, fader_top + fader_h - gain_fill_h, 7.0, gain_fill_h),
        radii: [3.5; 4],
        fill: DrumTriggerMixerColors::draw2d(accent),
        stroke: DrumTriggerMixerColors::draw2d(accent),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let thumb_y =
        (fader_top + fader_h - gain_fill_h - 4.0).clamp(fader_top, fader_top + fader_h - 8.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(fader_x - 8.0, thumb_y, 23.0, 9.0),
        radii: [3.0; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.panel_bg),
        stroke: DrumTriggerMixerColors::draw2d(colors.border_strong),
        stroke_width: 1.1,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(meter_x, fader_top, 9.0, fader_h),
        radii: [3.0; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.meter_track),
        stroke: DrumTriggerMixerColors::draw2d(colors.border_subtle),
        stroke_width: 0.7,
        opacity: 1.0,
    });

    let active_peak = if slot.enabled && !slot.mute {
        peak
    } else {
        0.0
    };
    if active_peak > 0.01 {
        let meter_fill_h = (fader_h * active_peak).max(2.0);
        let meter_y = fader_top + fader_h - meter_fill_h;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(meter_x + 1.0, meter_y, 7.0, meter_fill_h),
            radii: [2.0; 4],
            fill: DrumTriggerMixerColors::draw2d(led_color),
            stroke: DrumTriggerMixerColors::draw2d(led_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(meter_x, meter_y),
            end: Vec2::new(meter_x + 9.0, meter_y),
            color: DrumTriggerMixerColors::draw2d(colors.meter_peak),
            width: 1.5,
            opacity: 1.0,
        });
    }

    let pan_y = fader_top + fader_h + 8.0;
    let pan_track_x = rect.origin.x + 8.0;
    let pan_track_w = (rect.size.x - 16.0).max(40.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(pan_track_x, pan_y + 2.0, pan_track_w, 5.0),
        radii: [2.5; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.meter_track),
        stroke: DrumTriggerMixerColors::draw2d(colors.border_subtle),
        stroke_width: 0.7,
        opacity: 1.0,
    });
    let pan_norm = if slot.pan.is_finite() {
        (slot.pan.clamp(-1.0, 1.0) + 1.0) * 0.5
    } else {
        0.5
    };
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(pan_track_x + pan_track_w * pan_norm, pan_y + 4.5),
        radius: 3.5,
        fill: DrumTriggerMixerColors::draw2d(accent),
        stroke: DrumTriggerMixerColors::draw2d(colors.card_bg),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let pan_tune_text = format!(
        "{} · {} {}",
        format_pan_label(slot.pan),
        COPY_LABEL_TUNE,
        format_tune_semitones(slot.tune_semitones)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 7.0, pan_y + 12.0, rect.size.x - 14.0, 13.0),
        &pan_tune_text,
        9.0,
        DrumTriggerMixerColors::draw2d(colors.text_secondary),
    ));

    let env_text = format_envelope_summary(slot.attack_ms, slot.decay_ms);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 7.0, pan_y + 27.0, rect.size.x - 14.0, 13.0),
        &env_text,
        9.0,
        DrumTriggerMixerColors::draw2d(colors.text_secondary),
    ));

    let delay_text = format!(
        "{} {}",
        COPY_LABEL_FINE_DELAY,
        format_fine_delay_samples(slot.fine_delay_samples)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 7.0, pan_y + 42.0, rect.size.x - 14.0, 13.0),
        &delay_text,
        9.0,
        DrumTriggerMixerColors::draw2d(colors.text_secondary),
    ));

    let btn_y = rect.origin.y + rect.size.y - 28.0;
    let btn_gap = 4.0;
    let btn_w = ((rect.size.x - 14.0 - btn_gap * 2.0) / 3.0).max(24.0);
    let btn_x0 = rect.origin.x + 7.0;
    push_toggle_button(
        cmds,
        Rect::new(btn_x0, btn_y, btn_w, 20.0),
        COPY_BTN_MUTE,
        slot.mute,
        colors.mute_active,
        colors,
    );
    push_toggle_button(
        cmds,
        Rect::new(btn_x0 + btn_w + btn_gap, btn_y, btn_w, 20.0),
        COPY_BTN_SOLO,
        slot.solo,
        colors.solo_active,
        colors,
    );
    push_toggle_button(
        cmds,
        Rect::new(btn_x0 + (btn_w + btn_gap) * 2.0, btn_y, btn_w, 20.0),
        "Ø",
        slot.polarity_inverted,
        colors.polarity_active,
        colors,
    );
}

pub fn push_slot_mixer_strips_commands(
    state: &DrumTriggerMixerState,
    rect: Rect,
    colors: &DrumTriggerMixerColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.panel_bg),
        stroke: DrumTriggerMixerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 140.0, 18.0),
        COPY_SECTION_STRIPS,
        12.0,
        DrumTriggerMixerColors::draw2d(colors.text_primary),
    ));

    if rect.size.x >= 720.0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 110.0, rect.origin.y + 9.0, 420.0, 16.0),
            COPY_SECTION_STRIPS_HINT,
            10.0,
            DrumTriggerMixerColors::draw2d(colors.text_secondary),
        ));
    }

    let pad = 10.0;
    let gap = if rect.size.x >= 1160.0 { 8.0 } else { 6.0 };
    let strips_top = rect.origin.y + 30.0;
    let strips_h = (rect.size.y - 40.0).max(150.0);
    let inner_w = (rect.size.x - pad * 2.0).max(400.0);
    let strip_w =
        ((inner_w - gap * (MAX_MIXER_SLOTS as f32 - 1.0)) / MAX_MIXER_SLOTS as f32).max(48.0);

    for (idx, slot) in state.slots.iter().take(MAX_MIXER_SLOTS).enumerate() {
        let sx = rect.origin.x + pad + (strip_w + gap) * idx as f32;
        let strip_rect = Rect::new(sx, strips_top, strip_w, strips_h);
        push_single_slot_strip(slot, idx == state.selected_slot, strip_rect, colors, cmds);
    }

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= SLOT_STRIPS_MAX_PRIMITIVES);
    count
}
