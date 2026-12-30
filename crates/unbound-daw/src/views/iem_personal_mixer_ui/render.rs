use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::iem_personal_mixer_ui::copy::copy_text;
use crate::views::iem_personal_mixer_ui::state::{
    IemBusSnapshot, IemChannelStripState, IemPersonalMixerViewState, dbfs_to_norm, gain_db_to_norm,
    gr_db_to_norm, pan_to_norm,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

pub type Draw2dPrimitive = Draw2dCommand;

pub const DRAW2D_PRIMITIVE_BUDGET: usize = 1000;
pub const MAX_VISIBLE_BUS_TABS: usize = 8;
pub const MAX_VISIBLE_CHANNELS: usize = 8;

#[derive(Clone, Copy)]
struct IemPalette {
    canvas: Draw2dColor,
    panel: Draw2dColor,
    card: Draw2dColor,
    overlay: Draw2dColor,
    border_subtle: Draw2dColor,
    border_strong: Draw2dColor,
    control_border: Draw2dColor,
    divider: Draw2dColor,
    focus_ring: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    text_disabled: Draw2dColor,
    text_on_accent: Draw2dColor,
    accent: Draw2dColor,
    accent_soft: Draw2dColor,
    selection_fill: Draw2dColor,
    selection_border: Draw2dColor,
    meter_bg: Draw2dColor,
    meter_green: Draw2dColor,
    meter_yellow: Draw2dColor,
    meter_red: Draw2dColor,
    meter_clip: Draw2dColor,
    meter_peak: Draw2dColor,
    lcd_bg: Draw2dColor,
    lcd_border: Draw2dColor,
    lcd_digits: Draw2dColor,
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_warn_soft: Draw2dColor,
    status_err: Draw2dColor,
    status_err_soft: Draw2dColor,
    tokens: &'static StudioThemeTokens,
}

impl IemPalette {
    const fn from_theme(theme: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme);
        Self {
            canvas: tokens.surface.canvas.to_draw2d(),
            panel: tokens.surface.panel.to_draw2d(),
            card: tokens.surface.card.to_draw2d(),
            overlay: tokens.surface.overlay.to_draw2d(),
            border_subtle: tokens.border.subtle.to_draw2d(),
            border_strong: tokens.border.strong.to_draw2d(),
            control_border: tokens.border.control_border.to_draw2d(),
            divider: tokens.border.divider.to_draw2d(),
            focus_ring: tokens.border.focus_ring.to_draw2d(),
            text_primary: tokens.text.primary.to_draw2d(),
            text_secondary: tokens.text.secondary.to_draw2d(),
            text_disabled: tokens.text.disabled.to_draw2d(),
            text_on_accent: tokens.text.on_accent.to_draw2d(),
            accent: tokens.accent.primary.to_draw2d(),
            accent_soft: tokens.accent.soft.to_draw2d(),
            selection_fill: tokens.accent.selection_fill.to_draw2d(),
            selection_border: tokens.accent.selection_border.to_draw2d(),
            meter_bg: tokens.acoustic_meter.track_bg.to_draw2d(),
            meter_green: tokens.acoustic_meter.green.to_draw2d(),
            meter_yellow: tokens.acoustic_meter.yellow.to_draw2d(),
            meter_red: tokens.acoustic_meter.red.to_draw2d(),
            meter_clip: tokens.acoustic_meter.clip.to_draw2d(),
            meter_peak: tokens.acoustic_meter.peak_hold.to_draw2d(),
            lcd_bg: tokens.lcd.background.to_draw2d(),
            lcd_border: tokens.lcd.border.to_draw2d(),
            lcd_digits: tokens.lcd.primary_digits.to_draw2d(),
            status_ok: tokens.status.success.to_draw2d(),
            status_ok_soft: tokens.status.success_soft.to_draw2d(),
            status_warn: tokens.status.warning.to_draw2d(),
            status_warn_soft: tokens.status.warning_soft.to_draw2d(),
            status_err: tokens.status.error.to_draw2d(),
            status_err_soft: tokens.status.error_soft.to_draw2d(),
            tokens,
        }
    }

    const fn transparent() -> Draw2dColor {
        Draw2dColor::Token(Token::NONE)
    }

    const fn track_accent(&self, index: usize) -> Draw2dColor {
        self.tokens.track_swatch(index).accent_bar.to_draw2d()
    }
}

fn push_bounded(out: &mut Vec<Draw2dPrimitive>, cmd: Draw2dPrimitive) {
    if out.len() < DRAW2D_PRIMITIVE_BUDGET {
        out.push(cmd);
    }
}

fn meter_color(norm: f32, pal: &IemPalette) -> Draw2dColor {
    if norm >= 0.96 {
        pal.meter_clip
    } else if norm >= 0.86 {
        pal.meter_red
    } else if norm >= 0.70 {
        pal.meter_yellow
    } else {
        pal.meter_green
    }
}

fn render_header(
    out: &mut Vec<Draw2dPrimitive>,
    pal: &IemPalette,
    bus: Option<&IemBusSnapshot>,
    rect: Rect,
) {
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [8.0; 4],
            fill: pal.panel,
            stroke: pal.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 220.0, 22.0),
            copy_text("panel_title"),
            15.0,
            pal.text_primary,
        ),
    );
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(rect.origin.x + 14.0, rect.origin.y + 30.0, 260.0, 16.0),
            copy_text("panel_subtitle"),
            11.0,
            pal.text_secondary,
        ),
    );

    let pill_h = 24.0;
    let pill_y = rect.origin.y + (rect.size.y - pill_h) * 0.5;
    let mut right_x = rect.origin.x + rect.size.x - 14.0;

    if let Some(active) = bus {
        let warn_w = 108.0;
        let warn_rect = Rect::new(right_x - warn_w, pill_y, warn_w, pill_h);
        let (warn_fill, warn_stroke, warn_fg, warn_text) = if active.protection.sustained_warning {
            (
                pal.status_err_soft,
                pal.status_err,
                pal.status_err,
                copy_text("warning_sustained"),
            )
        } else {
            (
                pal.status_ok_soft,
                pal.status_ok,
                pal.status_ok,
                copy_text("warning_normal"),
            )
        };
        push_bounded(
            out,
            Draw2dCommand::RoundedRect {
                rect: warn_rect,
                radii: [5.0; 4],
                fill: warn_fill,
                stroke: warn_stroke,
                stroke_width: 1.0,
                opacity: 1.0,
            },
        );
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(
                    warn_rect.origin.x + 8.0,
                    warn_rect.origin.y + 4.0,
                    warn_w - 16.0,
                    16.0,
                ),
                warn_text,
                10.5,
                warn_fg,
            ),
        );
        right_x -= warn_w + 8.0;

        let duck_w = 92.0;
        let duck_rect = Rect::new(right_x - duck_w, pill_y, duck_w, pill_h);
        let (duck_fill, duck_stroke, duck_fg, duck_text) = if active.protection.cue_duck_active {
            (
                pal.status_warn_soft,
                pal.status_warn,
                pal.status_warn,
                copy_text("duck_active"),
            )
        } else {
            (
                pal.card,
                pal.border_subtle,
                pal.text_secondary,
                copy_text("duck_idle"),
            )
        };
        push_bounded(
            out,
            Draw2dCommand::RoundedRect {
                rect: duck_rect,
                radii: [5.0; 4],
                fill: duck_fill,
                stroke: duck_stroke,
                stroke_width: 1.0,
                opacity: 1.0,
            },
        );
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(
                    duck_rect.origin.x + 8.0,
                    duck_rect.origin.y + 4.0,
                    duck_w - 16.0,
                    16.0,
                ),
                duck_text,
                10.5,
                duck_fg,
            ),
        );
        right_x -= duck_w + 8.0;

        let split_w = 136.0;
        let split_rect = Rect::new(right_x - split_w, pill_y, split_w, pill_h);
        let (split_fill, split_stroke, split_fg, split_text) = if active.click_to_left_split {
            (
                pal.selection_fill,
                pal.selection_border,
                pal.text_primary,
                copy_text("split_mode_on"),
            )
        } else if active.stereo_mode {
            (
                pal.card,
                pal.control_border,
                pal.text_secondary,
                copy_text("split_mode_off"),
            )
        } else {
            (
                pal.card,
                pal.control_border,
                pal.text_secondary,
                copy_text("mono_mode"),
            )
        };
        push_bounded(
            out,
            Draw2dCommand::RoundedRect {
                rect: split_rect,
                radii: [5.0; 4],
                fill: split_fill,
                stroke: split_stroke,
                stroke_width: 1.0,
                opacity: 1.0,
            },
        );
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(
                    split_rect.origin.x + 8.0,
                    split_rect.origin.y + 4.0,
                    split_w - 16.0,
                    16.0,
                ),
                split_text,
                10.5,
                split_fg,
            ),
        );
    }
}

fn render_bus_selector(
    out: &mut Vec<Draw2dPrimitive>,
    pal: &IemPalette,
    state: &IemPersonalMixerViewState,
    rect: Rect,
) {
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: pal.panel,
            stroke: pal.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    if state.buses.is_empty() {
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, 200.0, 18.0),
                copy_text("bus_empty"),
                11.0,
                pal.text_disabled,
            ),
        );
        return;
    }

    let label_w = 88.0;
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(rect.origin.x + 12.0, rect.origin.y + 10.0, label_w, 18.0),
            copy_text("bus_selector_label"),
            10.5,
            pal.text_secondary,
        ),
    );

    let count = state.buses.len().min(MAX_VISIBLE_BUS_TABS);
    let overflow = state.buses.len() > MAX_VISIBLE_BUS_TABS;
    let gap = 6.0;
    let avail_w = (rect.size.x - label_w - 28.0 - if overflow { 100.0 } else { 0.0 }).max(80.0);
    let tab_w =
        ((avail_w - gap * (count.saturating_sub(1) as f32)) / (count as f32)).clamp(64.0, 138.0);
    let tab_h = (rect.size.y - 10.0).max(20.0);
    let tab_y = rect.origin.y + 5.0;

    for idx in 0..count {
        let Some(bus) = state.buses.get(idx) else {
            break;
        };
        let x = rect.origin.x + label_w + 16.0 + idx as f32 * (tab_w + gap);
        let tab_rect = Rect::new(x, tab_y, tab_w, tab_h);
        let selected = idx == state.active_bus_index;
        let fill = if selected {
            pal.selection_fill
        } else {
            pal.card
        };
        let stroke = if selected {
            pal.focus_ring
        } else {
            pal.control_border
        };
        let fg = if selected {
            pal.text_primary
        } else {
            pal.text_secondary
        };

        push_bounded(
            out,
            Draw2dCommand::RoundedRect {
                rect: tab_rect,
                radii: [5.0; 4],
                fill,
                stroke,
                stroke_width: if selected { 1.5 } else { 1.0 },
                opacity: 1.0,
            },
        );
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(x + 8.0, tab_y + 6.0, (tab_w - 26.0).max(20.0), 16.0),
                &bus.musician_name_zh,
                10.5,
                fg,
            ),
        );
        let dot_color = if bus.protection.sustained_warning {
            pal.status_err
        } else if bus.protection.cue_duck_active {
            pal.status_warn
        } else {
            pal.status_ok
        };
        push_bounded(
            out,
            Draw2dCommand::Circle {
                center: Vec2::new(x + tab_w - 10.0, tab_y + tab_h * 0.5),
                radius: 3.5,
                fill: dot_color,
                stroke: IemPalette::transparent(),
                stroke_width: 0.0,
                opacity: 1.0,
            },
        );
    }

    if overflow {
        let ox = rect.origin.x + rect.size.x - 104.0;
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(ox, rect.origin.y + 10.0, 96.0, 18.0),
                copy_text("bus_overflow"),
                10.0,
                pal.text_disabled,
            ),
        );
    }
}

fn render_channel_strip(
    out: &mut Vec<Draw2dPrimitive>,
    pal: &IemPalette,
    ch: &IemChannelStripState,
    idx: usize,
    rect: Rect,
) {
    let accent = pal.track_accent(idx);
    let border = if ch.solo {
        pal.status_warn
    } else if ch.muted {
        pal.divider
    } else {
        pal.border_subtle
    };

    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: pal.card,
            stroke: border,
            stroke_width: 1.0,
            opacity: if ch.muted { 0.72 } else { 1.0 },
        },
    );

    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(
                rect.origin.x + 1.0,
                rect.origin.y + 1.0,
                rect.size.x - 2.0,
                4.0,
            ),
            radii: [3.0, 3.0, 0.0, 0.0],
            fill: accent,
            stroke: IemPalette::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );

    let title = if ch.label_zh.is_empty() {
        ch.kind.label_zh()
    } else {
        ch.label_zh.as_str()
    };
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 10.0,
                rect.size.x - 12.0,
                16.0,
            ),
            title,
            10.5,
            pal.text_primary,
        ),
    );

    let knob_cx = rect.origin.x + rect.size.x * 0.5;
    let knob_cy = rect.origin.y + 48.0;
    let knob_r = 14.0;
    push_bounded(
        out,
        Draw2dCommand::Circle {
            center: Vec2::new(knob_cx, knob_cy),
            radius: knob_r,
            fill: pal.overlay,
            stroke: pal.control_border,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    let pan_norm = pan_to_norm(ch.pan);
    let angle = (-2.356_f32) + pan_norm * 4.712_f32;
    let px = knob_cx + angle.sin() * (knob_r - 3.0);
    let py = knob_cy - angle.cos() * (knob_r - 3.0);
    push_bounded(
        out,
        Draw2dCommand::Line {
            start: Vec2::new(knob_cx, knob_cy),
            end: Vec2::new(px, py),
            color: pal.accent,
            width: 2.0,
            opacity: 1.0,
        },
    );

    let pan_label = format!("{} {:.0}%", copy_text("pan_label"), ch.pan * 100.0);
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 4.0,
                rect.origin.y + 66.0,
                rect.size.x - 8.0,
                14.0,
            ),
            pan_label,
            9.0,
            pal.text_secondary,
        ),
    );

    let controls_top = rect.origin.y + 88.0;
    let bottom_reserved = 64.0;
    let track_h = (rect.size.y - 88.0 - bottom_reserved).max(40.0);

    let fader_w = 10.0;
    let fader_x = rect.origin.x + rect.size.x * 0.34 - fader_w * 0.5;
    let fader_rect = Rect::new(fader_x, controls_top, fader_w, track_h);
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect: fader_rect,
            radii: [3.0; 4],
            fill: pal.meter_bg,
            stroke: pal.divider,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    let gain_norm = gain_db_to_norm(ch.gain_db);
    let fill_h = (track_h * gain_norm).max(2.0);
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(
                fader_x + 1.0,
                controls_top + track_h - fill_h,
                fader_w - 2.0,
                fill_h,
            ),
            radii: [2.0; 4],
            fill: if ch.muted { pal.text_disabled } else { accent },
            stroke: IemPalette::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );

    let thumb_y = (controls_top + track_h * (1.0 - gain_norm) - 5.0)
        .clamp(controls_top, controls_top + track_h - 10.0);
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(fader_x - 8.0, thumb_y, fader_w + 16.0, 10.0),
            radii: [2.0; 4],
            fill: pal.text_primary,
            stroke: pal.border_strong,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    let meter_w = 6.0;
    let meter_l_x = rect.origin.x + rect.size.x * 0.68;
    let meter_r_x = meter_l_x + meter_w + 3.0;
    let norm_l = dbfs_to_norm(ch.meter_l_dbfs);
    let norm_r = dbfs_to_norm(ch.meter_r_dbfs);
    push_bounded(
        out,
        Draw2dCommand::Rect {
            rect: Rect::new(meter_l_x, controls_top, meter_w, track_h),
            fill: pal.meter_bg,
            stroke: IemPalette::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );
    push_bounded(
        out,
        Draw2dCommand::Rect {
            rect: Rect::new(meter_r_x, controls_top, meter_w, track_h),
            fill: pal.meter_bg,
            stroke: IemPalette::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );

    let h_l = track_h * norm_l;
    let h_r = track_h * norm_r;
    if h_l > 0.5 {
        push_bounded(
            out,
            Draw2dCommand::Rect {
                rect: Rect::new(meter_l_x, controls_top + track_h - h_l, meter_w, h_l),
                fill: meter_color(norm_l, pal),
                stroke: IemPalette::transparent(),
                stroke_width: 0.0,
                opacity: 1.0,
            },
        );
    }
    if h_r > 0.5 {
        push_bounded(
            out,
            Draw2dCommand::Rect {
                rect: Rect::new(meter_r_x, controls_top + track_h - h_r, meter_w, h_r),
                fill: meter_color(norm_r, pal),
                stroke: IemPalette::transparent(),
                stroke_width: 0.0,
                opacity: 1.0,
            },
        );
    }

    let gain_text = format!("{:+.1}", ch.gain_db);
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + rect.size.y - 54.0,
                rect.size.x - 16.0,
                18.0,
            ),
            radii: [3.0; 4],
            fill: pal.lcd_bg,
            stroke: pal.lcd_border,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 10.0,
                rect.origin.y + rect.size.y - 52.0,
                rect.size.x - 20.0,
                14.0,
            ),
            gain_text,
            9.5,
            pal.lcd_digits,
        ),
    );

    let btn_y = rect.origin.y + rect.size.y - 28.0;
    let btn_w = ((rect.size.x - 20.0) * 0.5).max(20.0);
    let mute_rect = Rect::new(rect.origin.x + 8.0, btn_y, btn_w, 20.0);
    let solo_rect = Rect::new(rect.origin.x + 12.0 + btn_w, btn_y, btn_w, 20.0);

    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect: mute_rect,
            radii: [3.0; 4],
            fill: if ch.muted {
                pal.status_err_soft
            } else {
                pal.panel
            },
            stroke: if ch.muted {
                pal.status_err
            } else {
                pal.control_border
            },
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(
                mute_rect.origin.x + 4.0,
                mute_rect.origin.y + 3.0,
                btn_w - 8.0,
                14.0,
            ),
            copy_text("mute_label"),
            9.0,
            if ch.muted {
                pal.status_err
            } else {
                pal.text_secondary
            },
        ),
    );

    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect: solo_rect,
            radii: [3.0; 4],
            fill: if ch.solo {
                pal.status_warn_soft
            } else {
                pal.panel
            },
            stroke: if ch.solo {
                pal.status_warn
            } else {
                pal.control_border
            },
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(
                solo_rect.origin.x + 4.0,
                solo_rect.origin.y + 3.0,
                btn_w - 8.0,
                14.0,
            ),
            copy_text("solo_label"),
            9.0,
            if ch.solo {
                pal.status_warn
            } else {
                pal.text_secondary
            },
        ),
    );

    if ch.duck_target {
        push_bounded(
            out,
            Draw2dCommand::Circle {
                center: Vec2::new(rect.origin.x + rect.size.x - 10.0, rect.origin.y + 18.0),
                radius: 3.0,
                fill: pal.status_warn,
                stroke: IemPalette::transparent(),
                stroke_width: 0.0,
                opacity: 1.0,
            },
        );
    }
}

fn render_protection_sidebar(
    out: &mut Vec<Draw2dPrimitive>,
    pal: &IemPalette,
    bus: &IemBusSnapshot,
    rect: Rect,
) {
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [8.0; 4],
            fill: pal.panel,
            stroke: if bus.protection.sustained_warning {
                pal.status_err
            } else {
                pal.border_subtle
            },
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 12.0,
                rect.origin.y + 10.0,
                rect.size.x - 24.0,
                18.0,
            ),
            copy_text("protection_title"),
            12.0,
            pal.text_primary,
        ),
    );

    let lamp_cy = rect.origin.y + 42.0;
    let lamp_color = if bus.protection.sustained_warning {
        pal.status_err
    } else if bus.protection.limiter_gr_db.abs() > 0.2 {
        pal.status_warn
    } else {
        pal.status_ok
    };
    push_bounded(
        out,
        Draw2dCommand::Circle {
            center: Vec2::new(rect.origin.x + 22.0, lamp_cy),
            radius: 7.0,
            fill: lamp_color,
            stroke: pal.border_strong,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 36.0,
                lamp_cy - 8.0,
                rect.size.x - 48.0,
                16.0,
            ),
            if bus.protection.sustained_warning {
                copy_text("warning_sustained")
            } else if bus.protection.limiter_gr_db.abs() > 0.2 {
                copy_text("limiter_active")
            } else {
                copy_text("limiter_idle")
            },
            10.5,
            lamp_color,
        ),
    );

    let bar_top = rect.origin.y + 72.0;
    let bar_h = (rect.size.y - 208.0).max(52.0);
    let col_w = ((rect.size.x - 44.0) / 3.0).max(16.0);

    let gr_x = rect.origin.x + 14.0;
    let l_x = gr_x + col_w + 8.0;
    let r_x = l_x + col_w + 8.0;

    push_bounded(
        out,
        Draw2dCommand::Rect {
            rect: Rect::new(gr_x, bar_top, col_w, bar_h),
            fill: pal.meter_bg,
            stroke: pal.divider,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    let gr_norm = gr_db_to_norm(bus.protection.limiter_gr_db);
    let gr_fill_h = bar_h * gr_norm;
    if gr_fill_h > 0.5 {
        push_bounded(
            out,
            Draw2dCommand::Rect {
                rect: Rect::new(gr_x + 1.0, bar_top, (col_w - 2.0).max(2.0), gr_fill_h),
                fill: pal.status_warn,
                stroke: IemPalette::transparent(),
                stroke_width: 0.0,
                opacity: 1.0,
            },
        );
    }

    let pk_l = dbfs_to_norm(bus.protection.peak_l_dbfs);
    let pk_r = dbfs_to_norm(bus.protection.peak_r_dbfs);
    for (mx, norm) in [(l_x, pk_l), (r_x, pk_r)] {
        push_bounded(
            out,
            Draw2dCommand::Rect {
                rect: Rect::new(mx, bar_top, col_w, bar_h),
                fill: pal.meter_bg,
                stroke: pal.divider,
                stroke_width: 1.0,
                opacity: 1.0,
            },
        );
        let fh = bar_h * norm;
        if fh > 0.5 {
            push_bounded(
                out,
                Draw2dCommand::Rect {
                    rect: Rect::new(mx + 1.0, bar_top + bar_h - fh, (col_w - 2.0).max(2.0), fh),
                    fill: meter_color(norm, pal),
                    stroke: IemPalette::transparent(),
                    stroke_width: 0.0,
                    opacity: 1.0,
                },
            );
        }
        let ceil_norm = dbfs_to_norm(bus.protection.ceiling_dbfs);
        let ceil_y = bar_top + bar_h * (1.0 - ceil_norm);
        push_bounded(
            out,
            Draw2dCommand::Line {
                start: Vec2::new(mx, ceil_y),
                end: Vec2::new(mx + col_w, ceil_y),
                color: pal.meter_peak,
                width: 1.5,
                opacity: 1.0,
            },
        );
    }

    let label_y = bar_top + bar_h + 6.0;
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(gr_x, label_y, col_w, 14.0),
            copy_text("limiter_gr"),
            9.0,
            pal.text_secondary,
        ),
    );
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(l_x, label_y, col_w, 14.0),
            copy_text("left_channel"),
            9.0,
            pal.text_secondary,
        ),
    );
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(r_x, label_y, col_w, 14.0),
            copy_text("right_channel"),
            9.0,
            pal.text_secondary,
        ),
    );

    let info_y = label_y + 22.0;
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x + 12.0, info_y, rect.size.x - 24.0, 22.0),
            radii: [4.0; 4],
            fill: pal.lcd_bg,
            stroke: pal.lcd_border,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(rect.origin.x + 18.0, info_y + 4.0, rect.size.x - 36.0, 14.0),
            format!(
                "{} {:.1}",
                copy_text("ceiling_label"),
                bus.protection.ceiling_dbfs
            ),
            9.5,
            pal.lcd_digits,
        ),
    );

    let exp_y = info_y + 30.0;
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(rect.origin.x + 12.0, exp_y, rect.size.x - 24.0, 14.0),
            copy_text("exposure_label"),
            9.5,
            pal.text_secondary,
        ),
    );
    let exp_bar_y = exp_y + 18.0;
    let exp_w = (rect.size.x - 24.0).max(20.0);
    let exp_ratio = if bus.protection.exposure_ratio.is_finite() {
        bus.protection.exposure_ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x + 12.0, exp_bar_y, exp_w, 8.0),
            radii: [4.0; 4],
            fill: pal.meter_bg,
            stroke: IemPalette::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );
    if exp_ratio > 0.01 {
        push_bounded(
            out,
            Draw2dCommand::RoundedRect {
                rect: Rect::new(rect.origin.x + 12.0, exp_bar_y, exp_w * exp_ratio, 8.0),
                radii: [4.0; 4],
                fill: if exp_ratio > 0.8 {
                    pal.status_err
                } else if exp_ratio > 0.55 {
                    pal.status_warn
                } else {
                    pal.accent
                },
                stroke: IemPalette::transparent(),
                stroke_width: 0.0,
                opacity: 1.0,
            },
        );
    }

    let route_y = exp_bar_y + 18.0;
    if bus.click_to_left_split {
        push_bounded(
            out,
            Draw2dCommand::RoundedRect {
                rect: Rect::new(rect.origin.x + 12.0, route_y, rect.size.x - 24.0, 42.0),
                radii: [5.0; 4],
                fill: pal.accent_soft,
                stroke: pal.selection_border,
                stroke_width: 1.0,
                opacity: 1.0,
            },
        );
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 18.0,
                    route_y + 6.0,
                    rect.size.x - 36.0,
                    14.0,
                ),
                copy_text("split_left_route"),
                9.5,
                pal.text_on_accent,
            ),
        );
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 18.0,
                    route_y + 22.0,
                    rect.size.x - 36.0,
                    14.0,
                ),
                copy_text("split_right_route"),
                9.5,
                pal.text_on_accent,
            ),
        );
    } else {
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 12.0,
                    route_y + 6.0,
                    rect.size.x - 24.0,
                    16.0,
                ),
                format!("{} {:+.1}", copy_text("master_label"), bus.master_gain_db),
                10.0,
                pal.text_primary,
            ),
        );
    }
}

#[must_use]
pub fn build_iem_personal_mixer_primitives(
    state: &IemPersonalMixerViewState,
    theme: DawThemeId,
    viewport: [f32; 4],
) -> Vec<Draw2dPrimitive> {
    let [vx, vy, vw, vh] = viewport;
    if !vx.is_finite()
        || !vy.is_finite()
        || !vw.is_finite()
        || !vh.is_finite()
        || vw <= 0.0
        || vh <= 0.0
    {
        return Vec::new();
    }

    let pal = IemPalette::from_theme(theme);
    let mut out = Vec::with_capacity(320);

    push_bounded(
        &mut out,
        Draw2dCommand::Rect {
            rect: Rect::new(vx, vy, vw, vh),
            fill: pal.canvas,
            stroke: IemPalette::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );

    let pad = 12.0;
    let inner_w = (vw - pad * 2.0).max(40.0);
    let header_h = 54.0;
    let bus_h = 38.0;

    let active_bus = state.active_bus();
    render_header(
        &mut out,
        &pal,
        active_bus,
        Rect::new(vx + pad, vy + pad, inner_w, header_h),
    );
    render_bus_selector(
        &mut out,
        &pal,
        state,
        Rect::new(vx + pad, vy + pad + header_h + 8.0, inner_w, bus_h),
    );

    let body_y = vy + pad + header_h + 8.0 + bus_h + 10.0;
    let body_h = (vy + vh - pad - body_y).max(120.0);
    let Some(bus) = active_bus else {
        push_bounded(
            &mut out,
            Draw2dCommand::text(
                Rect::new(vx + pad + 12.0, body_y + 12.0, inner_w - 24.0, 20.0),
                copy_text("bus_empty"),
                12.0,
                pal.text_disabled,
            ),
        );
        return out;
    };

    let sidebar_w = (inner_w * 0.24).clamp(168.0, 240.0);
    let mixer_w = (inner_w - sidebar_w - 10.0).max(120.0);
    let sidebar_rect = Rect::new(vx + pad + mixer_w + 10.0, body_y, sidebar_w, body_h);

    let visible = state.visible_channels(bus, MAX_VISIBLE_CHANNELS);
    if visible.is_empty() {
        push_bounded(
            &mut out,
            Draw2dCommand::RoundedRect {
                rect: Rect::new(vx + pad, body_y, mixer_w, body_h),
                radii: [8.0; 4],
                fill: pal.panel,
                stroke: pal.border_subtle,
                stroke_width: 1.0,
                opacity: 1.0,
            },
        );
        push_bounded(
            &mut out,
            Draw2dCommand::text(
                Rect::new(vx + pad + 16.0, body_y + 16.0, 200.0, 18.0),
                copy_text("channel_empty"),
                11.5,
                pal.text_disabled,
            ),
        );
    } else {
        let gap = 8.0;
        let strip_w = ((mixer_w - gap * (visible.len().saturating_sub(1) as f32))
            / (visible.len() as f32))
            .clamp(56.0, 148.0);
        for (idx, ch) in visible.iter().enumerate() {
            let sx = vx + pad + idx as f32 * (strip_w + gap);
            render_channel_strip(
                &mut out,
                &pal,
                ch,
                idx,
                Rect::new(sx, body_y, strip_w, body_h),
            );
        }
        if bus.channels.len() > MAX_VISIBLE_CHANNELS {
            push_bounded(
                &mut out,
                Draw2dCommand::text(
                    Rect::new(vx + pad + 6.0, body_y - 16.0, 140.0, 14.0),
                    copy_text("channel_overflow"),
                    9.0,
                    pal.text_disabled,
                ),
            );
        }
    }

    render_protection_sidebar(&mut out, &pal, bus, sidebar_rect);
    out
}
