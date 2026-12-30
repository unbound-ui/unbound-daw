use std::f32::consts::PI;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::motorized_fader_bank_ui::copy::{
    COPY_BTN_MUTE, COPY_BTN_REC_ARM, COPY_BTN_SELECT, COPY_BTN_SOLO, COPY_FOOTER_HINT,
    COPY_PANEL_TITLE, COPY_TARGET_GHOST_LEGEND, format_bank_badge_zh, format_fader_db_zh,
    format_strip_title_zh, format_vpot_label_zh, strip_status_badge_zh,
};
use crate::views::motorized_fader_bank_ui::state::{
    FADER_BANK_STRIP_COUNT, FADER_SCALE_TICK_COUNT, FaderBankViewState, StripSlotGeometry,
    VPOT_LED_COUNT, compute_bank_geometry, estimate_fader_bank_primitives, fader_14bit_to_norm,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

const SCALE_TICK_FRACTIONS: [f32; FADER_SCALE_TICK_COUNT] = [0.05, 0.25, 0.5, 0.75, 0.95];

#[must_use]
fn to_rect(tuple: (f32, f32, f32, f32)) -> Rect {
    Rect::new(tuple.0, tuple.1, tuple.2, tuple.3)
}

#[must_use]
fn transparent_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

#[must_use]
pub fn build_fader_bank_commands(
    state: &FaderBankViewState,
    bounds: (f32, f32, f32, f32),
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let geom = compute_bank_geometry(bounds);
    let budget = estimate_fader_bank_primitives(state);
    let mut cmds = Vec::with_capacity(budget.estimated_primitives);

    let bg_canvas = tokens.surface.canvas.to_draw2d();
    let bg_panel = tokens.surface.panel.to_draw2d();
    let bg_card = tokens.surface.card.to_draw2d();
    let bg_overlay = tokens.surface.overlay.to_draw2d();
    let border_subtle = tokens.border.subtle.to_draw2d();
    let border_strong = tokens.border.strong.to_draw2d();
    let border_control = tokens.border.control_border.to_draw2d();
    let text_primary = tokens.text.primary.to_draw2d();
    let text_secondary = tokens.text.secondary.to_draw2d();
    let text_on_accent = tokens.text.on_accent.to_draw2d();
    let accent_primary = tokens.accent.primary.to_draw2d();
    let accent_soft = tokens.accent.soft.to_draw2d();
    let accent_sel_fill = tokens.accent.selection_fill.to_draw2d();
    let accent_sel_border = tokens.accent.selection_border.to_draw2d();
    let lcd_bg = tokens.lcd.background.to_draw2d();
    let lcd_border = tokens.lcd.border.to_draw2d();
    let lcd_digits = tokens.lcd.primary_digits.to_draw2d();
    let lcd_label = tokens.lcd.secondary_label.to_draw2d();
    let lcd_glow = tokens.lcd.active_glow.to_draw2d();
    let status_warn = tokens.status.warning.to_draw2d();
    let status_warn_soft = tokens.status.warning_soft.to_draw2d();
    let status_error = tokens.status.error.to_draw2d();
    let status_error_soft = tokens.status.error_soft.to_draw2d();
    let status_ok = tokens.status.success.to_draw2d();
    let status_ok_soft = tokens.status.success_soft.to_draw2d();
    let meter_off = tokens.acoustic_meter.segment_off.to_draw2d();
    let meter_track = tokens.acoustic_meter.track_bg.to_draw2d();
    let none = transparent_color();

    cmds.push(Draw2dCommand::Rect {
        rect: to_rect(geom.bounds),
        fill: bg_canvas,
        stroke: none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: to_rect(geom.header),
        radii: [4.0; 4],
        fill: bg_panel,
        stroke: border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            geom.header.0 + 10.0,
            geom.header.1 + 6.0,
            (geom.header.2 * 0.42).max(60.0),
            (geom.header.3 - 10.0).max(12.0),
        ),
        COPY_PANEL_TITLE,
        13.0,
        text_primary,
    ));

    let bank_badge_w = (geom.header.2 * 0.46).max(80.0);
    let bank_badge_rect = Rect::new(
        geom.header.0 + geom.header.2 - bank_badge_w - 8.0,
        geom.header.1 + 5.0,
        bank_badge_w,
        (geom.header.3 - 10.0).max(14.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bank_badge_rect,
        radii: [3.0; 4],
        fill: accent_soft,
        stroke: accent_primary,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bank_badge_rect.origin.x + 6.0,
            bank_badge_rect.origin.y + 3.0,
            (bank_badge_rect.size.x - 12.0).max(20.0),
            (bank_badge_rect.size.y - 6.0).max(10.0),
        ),
        format_bank_badge_zh(state.bank_offset, state.protocol_label_zh),
        10.0,
        lcd_digits,
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: to_rect(geom.footer),
        radii: [3.0; 4],
        fill: bg_panel,
        stroke: border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let footer_text = if state.show_target_ghost {
        format!("{COPY_TARGET_GHOST_LEGEND} · {COPY_FOOTER_HINT}")
    } else {
        COPY_FOOTER_HINT.to_string()
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            geom.footer.0 + 10.0,
            geom.footer.1 + 3.0,
            (geom.footer.2 - 20.0).max(20.0),
            (geom.footer.3 - 6.0).max(10.0),
        ),
        footer_text,
        9.5,
        text_secondary,
    ));

    let mut i = 0usize;
    while i < FADER_BANK_STRIP_COUNT {
        let strip = &state.strips[i];
        let slot = &geom.strips[i];
        let swatch = tokens.track_swatch(strip.strip_index as usize);
        let strip_accent = swatch.accent_bar_draw2d();

        let (strip_fill, strip_border) = if strip.selected {
            (accent_sel_fill, accent_sel_border)
        } else {
            (bg_card, border_subtle)
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: to_rect(slot.outer),
            radii: [4.0; 4],
            fill: strip_fill,
            stroke: strip_border,
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: to_rect(slot.scribble),
            radii: [3.0; 4],
            fill: lcd_bg,
            stroke: if strip.touch_locked {
                lcd_glow
            } else {
                lcd_border
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                slot.scribble.0 + 4.0,
                slot.scribble.1 + 3.0,
                (slot.scribble.2 - 8.0).max(8.0),
                (slot.scribble.3 * 0.45).max(8.0),
            ),
            format_strip_title_zh(strip.strip_index, strip.track_label_zh),
            10.0,
            lcd_digits,
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                slot.scribble.0 + 4.0,
                slot.scribble.1 + slot.scribble.3 * 0.52,
                (slot.scribble.2 - 8.0).max(8.0),
                (slot.scribble.3 * 0.42).max(8.0),
            ),
            format_fader_db_zh(strip.fader_14bit),
            8.5,
            lcd_label,
        ));

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(slot.vpot_center.0, slot.vpot_center.1),
            radius: slot.vpot_radius,
            fill: bg_overlay,
            stroke: border_control,
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let vpot_val = strip.vpot_value_0_to_11.min(VPOT_LED_COUNT as u8);
        let ring_r = slot.vpot_radius + 4.0;
        let start_angle = PI * 0.75;
        let sweep = PI * 1.5;
        let mut led = 0usize;
        while led < VPOT_LED_COUNT {
            let frac = (led as f32) / ((VPOT_LED_COUNT - 1) as f32);
            let angle = start_angle + frac * sweep;
            let lx = slot.vpot_center.0 + angle.cos() * ring_r;
            let ly = slot.vpot_center.1 + angle.sin() * ring_r;
            let lit = led < (vpot_val as usize);
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(lx, ly),
                radius: 1.8,
                fill: if lit { strip_accent } else { meter_off },
                stroke: none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            led += 1;
        }

        cmds.push(Draw2dCommand::text(
            Rect::new(
                slot.vpot_box.0 + 2.0,
                slot.vpot_box.1 + slot.vpot_box.3 - 11.0,
                (slot.vpot_box.2 - 4.0).max(8.0),
                10.0,
            ),
            format_vpot_label_zh(strip.vpot_value_0_to_11),
            8.0,
            text_secondary,
        ));

        if let Some(badge_label) = strip_status_badge_zh(strip.touch_locked, strip.feedback_pending)
        {
            let (b_fill, b_stroke, b_text) = if strip.touch_locked {
                (status_warn_soft, status_warn, status_warn)
            } else {
                (status_ok_soft, status_ok, status_ok)
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: to_rect(slot.badge),
                radii: [2.5; 4],
                fill: b_fill,
                stroke: b_stroke,
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    slot.badge.0 + 3.0,
                    slot.badge.1 + 1.0,
                    (slot.badge.2 - 6.0).max(6.0),
                    (slot.badge.3 - 2.0).max(8.0),
                ),
                badge_label,
                8.0,
                b_text,
            ));
        }

        push_fader_slot(
            &mut cmds,
            slot,
            strip.fader_14bit,
            strip.target_14bit,
            strip.touch_locked,
            state.show_target_ghost,
            meter_track,
            border_strong,
            border_subtle,
            accent_soft,
            accent_primary,
            status_warn,
            bg_overlay,
            strip_accent,
            none,
        );

        push_strip_button(
            &mut cmds,
            slot.mute_btn,
            COPY_BTN_MUTE,
            strip.mute,
            status_warn_soft,
            status_warn,
            text_on_accent,
            bg_panel,
            border_control,
            text_secondary,
        );
        push_strip_button(
            &mut cmds,
            slot.solo_btn,
            COPY_BTN_SOLO,
            strip.solo,
            status_ok_soft,
            status_ok,
            text_on_accent,
            bg_panel,
            border_control,
            text_secondary,
        );
        push_strip_button(
            &mut cmds,
            slot.rec_arm_btn,
            COPY_BTN_REC_ARM,
            strip.rec_arm,
            status_error_soft,
            status_error,
            text_on_accent,
            bg_panel,
            border_control,
            text_secondary,
        );
        push_strip_button(
            &mut cmds,
            slot.select_btn,
            COPY_BTN_SELECT,
            strip.selected,
            accent_soft,
            accent_primary,
            text_primary,
            bg_panel,
            border_control,
            text_secondary,
        );

        i += 1;
    }

    cmds
}

#[allow(clippy::too_many_arguments)]
fn push_fader_slot(
    cmds: &mut Vec<Draw2dCommand>,
    slot: &StripSlotGeometry,
    fader_14bit: u16,
    target_14bit: u16,
    touch_locked: bool,
    show_target_ghost: bool,
    meter_track: Draw2dColor,
    border_strong: Draw2dColor,
    border_subtle: Draw2dColor,
    accent_soft: Draw2dColor,
    accent_primary: Draw2dColor,
    status_warn: Draw2dColor,
    bg_overlay: Draw2dColor,
    strip_accent: Draw2dColor,
    none: Draw2dColor,
) {
    let fx = slot.fader_track.0;
    let fy = slot.fader_track.1;
    let fw = slot.fader_track.2;
    let fh = slot.fader_track.3;
    let cx = fx + fw * 0.5;
    let groove_w = (fw * 0.14).clamp(4.0, 8.0);
    let groove_rect = Rect::new(cx - groove_w * 0.5, fy + 4.0, groove_w, (fh - 8.0).max(12.0));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: groove_rect,
        radii: [2.0; 4],
        fill: meter_track,
        stroke: border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for frac in SCALE_TICK_FRACTIONS {
        let ty = fy + fh - frac * fh;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(fx + 2.0, ty),
            end: Vec2::new(cx - groove_w * 0.5 - 2.0, ty),
            color: border_strong,
            width: 1.0,
            opacity: 0.7,
        });
    }

    let cap_w = (fw * 0.62).clamp(12.0, 38.0);
    let cap_h = (fh * 0.11).clamp(10.0, 20.0);
    let travel_h = (fh - cap_h - 4.0).max(4.0);

    if show_target_ghost {
        let target_norm = fader_14bit_to_norm(target_14bit);
        let ghost_y = fy + 2.0 + (1.0 - target_norm) * travel_h;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx - cap_w * 0.5, ghost_y, cap_w, cap_h),
            radii: [2.0; 4],
            fill: accent_soft,
            stroke: accent_primary,
            stroke_width: 1.0,
            opacity: 0.55,
        });
    }

    let fader_norm = fader_14bit_to_norm(fader_14bit);
    let cap_y = fy + 2.0 + (1.0 - fader_norm) * travel_h;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(cx - cap_w * 0.5, cap_y, cap_w, cap_h),
        radii: [3.0; 4],
        fill: bg_overlay,
        stroke: if touch_locked {
            status_warn
        } else {
            strip_accent
        },
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let notch_y = cap_y + cap_h * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx - cap_w * 0.36, notch_y),
        end: Vec2::new(cx + cap_w * 0.36, notch_y),
        color: if touch_locked { status_warn } else { none },
        width: if touch_locked { 1.5 } else { 1.0 },
        opacity: 1.0,
    });
}

#[allow(clippy::too_many_arguments)]
fn push_strip_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect_tuple: (f32, f32, f32, f32),
    label: &str,
    active: bool,
    active_fill: Draw2dColor,
    active_stroke: Draw2dColor,
    active_text: Draw2dColor,
    idle_fill: Draw2dColor,
    idle_stroke: Draw2dColor,
    idle_text: Draw2dColor,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: to_rect(rect_tuple),
        radii: [2.5; 4],
        fill: if active { active_fill } else { idle_fill },
        stroke: if active { active_stroke } else { idle_stroke },
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect_tuple.0 + 2.0,
            rect_tuple.1 + 1.0,
            (rect_tuple.2 - 4.0).max(4.0),
            (rect_tuple.3 - 2.0).max(8.0),
        ),
        label,
        8.5,
        if active { active_text } else { idle_text },
    ));
}
