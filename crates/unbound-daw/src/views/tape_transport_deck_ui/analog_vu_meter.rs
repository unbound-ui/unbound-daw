use std::f32::consts::FRAC_PI_4;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::tape_transport_deck_ui::copy::{
    COPY_VU_BALLISTIC_NOTE, COPY_VU_LEFT_CHANNEL, COPY_VU_OVERLOAD_LABEL, COPY_VU_PANEL_TITLE,
    COPY_VU_PEAK_LABEL, COPY_VU_REFERENCE_NOTE, COPY_VU_RIGHT_CHANNEL, format_vu_readout,
};
use crate::views::tape_transport_deck_ui::state::{
    ANALOG_VU_MAX_PRIMITIVES, AnalogVuBallistics, TapeTransportDeckLayout, TapeTransportDeckState,
    vu_db_to_norm,
};
use crate::views::tape_transport_deck_ui::theme_bridge::TapeDeckColors;

const SCALE_TICKS: [(f32, &str, bool); 9] = [
    (-20.0, "-20", false),
    (-10.0, "-10", false),
    (-7.0, "-7", false),
    (-5.0, "-5", false),
    (-3.0, "-3", false),
    (-1.0, "-1", false),
    (0.0, "0", true),
    (1.0, "+1", true),
    (3.0, "+3", true),
];

pub fn push_analog_vu_meter_commands(
    state: &TapeTransportDeckState,
    layout: &TapeTransportDeckLayout,
    colors: &TapeDeckColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.vu_panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: TapeDeckColors::draw2d(colors.panel_bg),
        stroke: TapeDeckColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 10.0, 180.0, 18.0),
        COPY_VU_PANEL_TITLE,
        13.0,
        TapeDeckColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + panel.size.x - 130.0,
            panel.origin.y + 11.0,
            118.0,
            14.0,
        ),
        COPY_VU_REFERENCE_NOTE,
        10.0,
        TapeDeckColors::draw2d(colors.scale_text),
    ));

    push_single_vu_meter(
        cmds,
        layout.vu_left_rect,
        COPY_VU_LEFT_CHANNEL,
        &state.left_vu,
        colors,
    );
    push_single_vu_meter(
        cmds,
        layout.vu_right_rect,
        COPY_VU_RIGHT_CHANNEL,
        &state.right_vu,
        colors,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + 14.0,
            panel.origin.y + panel.size.y - 20.0,
            panel.size.x - 28.0,
            14.0,
        ),
        COPY_VU_BALLISTIC_NOTE,
        9.5,
        TapeDeckColors::draw2d(colors.text_secondary),
    ));

    let emitted = cmds.len().saturating_sub(start_len);
    if emitted > ANALOG_VU_MAX_PRIMITIVES {
        cmds.truncate(start_len + ANALOG_VU_MAX_PRIMITIVES);
        return ANALOG_VU_MAX_PRIMITIVES;
    }
    emitted
}

fn push_single_vu_meter(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    channel_label: &str,
    vu: &AnalogVuBallistics,
    colors: &TapeDeckColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: TapeDeckColors::draw2d(colors.vu_face),
        stroke: TapeDeckColors::draw2d(colors.border_strong),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 10.0, rect.origin.y + 8.0, 68.0, 14.0),
        channel_label,
        10.5,
        TapeDeckColors::draw2d(colors.text_primary),
    ));

    let led_center = Vec2::new(rect.origin.x + rect.size.x - 42.0, rect.origin.y + 15.0);
    cmds.push(Draw2dCommand::Circle {
        center: led_center,
        radius: 4.5,
        fill: TapeDeckColors::draw2d(if vu.overload_led {
            colors.vu_danger
        } else {
            colors.border_subtle
        }),
        stroke: TapeDeckColors::draw2d(if vu.overload_led {
            colors.vu_danger
        } else {
            colors.border_strong
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 34.0,
            rect.origin.y + 9.0,
            28.0,
            12.0,
        ),
        COPY_VU_OVERLOAD_LABEL,
        9.0,
        TapeDeckColors::draw2d(if vu.overload_led {
            colors.status_error
        } else {
            colors.scale_text
        }),
    ));

    let dial_rect = Rect::new(
        rect.origin.x + 8.0,
        rect.origin.y + 26.0,
        rect.size.x - 16.0,
        (rect.size.y - 60.0).max(80.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: dial_rect,
        radii: [4.0; 4],
        fill: TapeDeckColors::draw2d(colors.plot_bg),
        stroke: TapeDeckColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pivot = Vec2::new(
        dial_rect.origin.x + dial_rect.size.x * 0.5,
        dial_rect.origin.y + dial_rect.size.y + 10.0,
    );
    let arc_r = (dial_rect.size.y * 0.90)
        .min(dial_rect.size.x * 0.56)
        .max(48.0);
    let half_sweep = FRAC_PI_4 * 0.92;
    let zero_norm = vu_db_to_norm(0.0);

    let arc_segments = 24usize;
    for i in 0..arc_segments {
        let t0 = i as f32 / arc_segments as f32;
        let t1 = (i + 1) as f32 / arc_segments as f32;
        let a0 = -half_sweep + t0 * (half_sweep * 2.0);
        let a1 = -half_sweep + t1 * (half_sweep * 2.0);
        let p0 = Vec2::new(pivot.x + a0.sin() * arc_r, pivot.y - a0.cos() * arc_r);
        let p1 = Vec2::new(pivot.x + a1.sin() * arc_r, pivot.y - a1.cos() * arc_r);
        let seg_color = if t0 >= zero_norm {
            colors.vu_danger
        } else {
            colors.scale_text
        };
        cmds.push(Draw2dCommand::Line {
            start: p0,
            end: p1,
            color: TapeDeckColors::draw2d(seg_color),
            width: if t0 >= zero_norm { 2.8 } else { 1.4 },
            opacity: 0.95,
        });
    }

    for &(tick_db, label, is_danger) in &SCALE_TICKS {
        let norm = vu_db_to_norm(tick_db);
        let angle = -half_sweep + norm * (half_sweep * 2.0);
        let inner = Vec2::new(
            pivot.x + angle.sin() * (arc_r - 7.0),
            pivot.y - angle.cos() * (arc_r - 7.0),
        );
        let outer = Vec2::new(
            pivot.x + angle.sin() * (arc_r + 3.0),
            pivot.y - angle.cos() * (arc_r + 3.0),
        );
        cmds.push(Draw2dCommand::Line {
            start: inner,
            end: outer,
            color: TapeDeckColors::draw2d(if is_danger {
                colors.vu_danger
            } else {
                colors.scale_text
            }),
            width: if tick_db == 0.0 { 2.0 } else { 1.2 },
            opacity: 1.0,
        });

        let lbl_r = arc_r - 17.0;
        let lx = pivot.x + angle.sin() * lbl_r - 10.0;
        let ly = pivot.y - angle.cos() * lbl_r - 5.0;
        cmds.push(Draw2dCommand::text(
            Rect::new(lx, ly, 22.0, 10.0),
            label,
            8.5,
            TapeDeckColors::draw2d(if is_danger {
                colors.vu_danger
            } else {
                colors.scale_text
            }),
        ));
    }

    let needle_norm = vu.needle_norm.clamp(0.0, 1.04);
    let needle_angle = -half_sweep + needle_norm * (half_sweep * 2.0);
    let needle_tip = Vec2::new(
        pivot.x + needle_angle.sin() * (arc_r + 4.0),
        pivot.y - needle_angle.cos() * (arc_r + 4.0),
    );
    let needle_base = Vec2::new(
        pivot.x + needle_angle.sin() * 14.0,
        pivot.y - needle_angle.cos() * 14.0,
    );
    let needle_color = if vu.vu_db() >= 0.0 {
        colors.vu_danger
    } else {
        colors.vu_needle
    };
    cmds.push(Draw2dCommand::Line {
        start: needle_base,
        end: needle_tip,
        color: TapeDeckColors::draw2d(needle_color),
        width: 2.0,
        opacity: 1.0,
    });

    let peak_angle = -half_sweep + vu.peak_norm.clamp(0.0, 1.0) * (half_sweep * 2.0);
    let peak_marker = Vec2::new(
        pivot.x + peak_angle.sin() * (arc_r + 2.0),
        pivot.y - peak_angle.cos() * (arc_r + 2.0),
    );
    cmds.push(Draw2dCommand::Circle {
        center: peak_marker,
        radius: 2.6,
        fill: TapeDeckColors::draw2d(colors.vu_warn),
        stroke: TapeDeckColors::draw2d(colors.vu_warn),
        stroke_width: 0.0,
        opacity: 0.95,
    });

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(pivot.x, dial_rect.origin.y + dial_rect.size.y - 2.0),
        radius: 5.0,
        fill: TapeDeckColors::draw2d(colors.reel_hub),
        stroke: TapeDeckColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let readout_y = rect.origin.y + rect.size.y - 24.0;
    let lcd_rect = Rect::new(rect.origin.x + 8.0, readout_y, rect.size.x - 16.0, 18.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lcd_rect,
        radii: [3.0; 4],
        fill: TapeDeckColors::draw2d(colors.lcd_bg),
        stroke: TapeDeckColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(lcd_rect.origin.x + 6.0, lcd_rect.origin.y + 3.0, 72.0, 12.0),
        format_vu_readout(vu.vu_db()),
        9.5,
        TapeDeckColors::draw2d(colors.lcd_digits),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lcd_rect.origin.x + lcd_rect.size.x - 84.0,
            lcd_rect.origin.y + 3.0,
            78.0,
            12.0,
        ),
        format!(
            "{COPY_VU_PEAK_LABEL} {}",
            format_vu_readout(vu.peak_vu_db())
        ),
        9.0,
        TapeDeckColors::draw2d(colors.scale_text),
    ));
}
