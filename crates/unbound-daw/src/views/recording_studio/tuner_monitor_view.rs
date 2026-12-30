use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use super::copy::{
    COPY_CLIP_ALERT, COPY_CLIP_SAFE, COPY_HPF_ANTI_POP, COPY_MONITOR_AUTO, COPY_MONITOR_HW_BYPASS,
    COPY_MONITOR_IN, COPY_MONITOR_OFF, COPY_SOFT_CLIP_GUARD, COPY_TUNER_SECTION, format_cents_zh,
    format_freq_zh,
};
use super::state::{MonitorModeUi, RecordingStudioLayout, RecordingStudioState};
use super::theme_bridge::RecordingStudioColors;

#[must_use]
pub fn push_tuner_monitor_commands(
    state: &RecordingStudioState,
    layout: &RecordingStudioLayout,
    colors: &RecordingStudioColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let r = layout.tuner_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: RecordingStudioColors::draw2d(colors.panel_bg),
        stroke: RecordingStudioColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 12.0, r.origin.y + 8.0, r.size.x - 24.0, 18.0),
        COPY_TUNER_SECTION,
        12.0,
        RecordingStudioColors::draw2d(colors.text_primary),
    ));

    let lcd = Rect::new(r.origin.x + 12.0, r.origin.y + 30.0, r.size.x - 24.0, 62.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lcd,
        radii: [6.0; 4],
        fill: RecordingStudioColors::draw2d(colors.lcd_bg),
        stroke: RecordingStudioColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(lcd.origin.x + 10.0, lcd.origin.y + 8.0, 56.0, 24.0),
        state.tuner.note_label.clone(),
        18.0,
        RecordingStudioColors::draw2d(colors.lcd_digits),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lcd.origin.x + 70.0,
            lcd.origin.y + 8.0,
            lcd.size.x - 80.0,
            16.0,
        ),
        format!(
            "{} · {}",
            format_freq_zh(state.tuner.freq_hz),
            format_cents_zh(state.tuner.cents_offset)
        ),
        11.0,
        RecordingStudioColors::draw2d(colors.text_secondary),
    ));

    let bar_x = lcd.origin.x + 10.0;
    let bar_y = lcd.origin.y + 42.0;
    let bar_w = (lcd.size.x - 20.0).max(40.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, bar_w, 8.0),
        radii: [4.0; 4],
        fill: RecordingStudioColors::draw2d(colors.meter_track),
        stroke: RecordingStudioColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let center_x = bar_x + bar_w * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center_x, bar_y - 2.0),
        end: Vec2::new(center_x, bar_y + 10.0),
        color: RecordingStudioColors::draw2d(colors.meter_green),
        width: 1.5,
        opacity: 1.0,
    });
    let norm_cents = (state.tuner.cents_offset.clamp(-50.0, 50.0) / 50.0) * 0.5 + 0.5;
    let needle_x = bar_x + bar_w * norm_cents;
    let needle_color = if state.tuner.cents_offset.abs() <= 5.0 {
        colors.meter_green
    } else if state.tuner.cents_offset.abs() <= 15.0 {
        colors.meter_yellow
    } else {
        colors.meter_red
    };
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(needle_x, bar_y + 4.0),
        radius: 5.0,
        fill: RecordingStudioColors::draw2d(needle_color),
        stroke: RecordingStudioColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let modes: [(MonitorModeUi, &str); 4] = [
        (MonitorModeUi::Off, COPY_MONITOR_OFF),
        (MonitorModeUi::In, COPY_MONITOR_IN),
        (MonitorModeUi::Auto, COPY_MONITOR_AUTO),
        (MonitorModeUi::HardwareDirectBypass, COPY_MONITOR_HW_BYPASS),
    ];
    let btn_y = lcd.origin.y + lcd.size.y + 8.0;
    let btn_gap = 4.0_f32;
    let btn_w = ((r.size.x - 24.0 - btn_gap * 3.0) / 4.0).max(40.0);
    for (idx, (mode, label)) in modes.iter().enumerate() {
        let bx = r.origin.x + 12.0 + (idx as f32) * (btn_w + btn_gap);
        let active = state.tuner.monitor_mode == *mode;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, btn_y, btn_w, 24.0),
            radii: [4.0; 4],
            fill: RecordingStudioColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.card_bg
            }),
            stroke: RecordingStudioColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(bx + 4.0, btn_y + 5.0, (btn_w - 8.0).max(16.0), 14.0),
            *label,
            10.0,
            RecordingStudioColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_secondary
            }),
        ));
    }

    let guard_y = btn_y + 30.0;
    if guard_y + 22.0 <= r.origin.y + r.size.y - 4.0 {
        let half_w = ((r.size.x - 30.0) * 0.5).max(60.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(r.origin.x + 12.0, guard_y, half_w, 22.0),
            radii: [4.0; 4],
            fill: RecordingStudioColors::draw2d(if state.tuner.hpf_enabled {
                colors.status_success_soft
            } else {
                colors.card_bg
            }),
            stroke: RecordingStudioColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(r.origin.x + 18.0, guard_y + 4.0, half_w - 12.0, 14.0),
            COPY_HPF_ANTI_POP,
            10.0,
            RecordingStudioColors::draw2d(colors.text_primary),
        ));

        let clip_x = r.origin.x + 18.0 + half_w;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(clip_x, guard_y, half_w, 22.0),
            radii: [4.0; 4],
            fill: RecordingStudioColors::draw2d(if state.tuner.clipped {
                colors.status_error_soft
            } else if state.tuner.soft_clip_enabled {
                colors.status_success_soft
            } else {
                colors.card_bg
            }),
            stroke: RecordingStudioColors::draw2d(if state.tuner.clipped {
                colors.meter_clip
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let clip_text = if state.tuner.clipped {
            COPY_CLIP_ALERT
        } else if state.tuner.soft_clip_enabled {
            COPY_SOFT_CLIP_GUARD
        } else {
            COPY_CLIP_SAFE
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(clip_x + 6.0, guard_y + 4.0, half_w - 12.0, 14.0),
            clip_text,
            10.0,
            RecordingStudioColors::draw2d(colors.text_primary),
        ));
    }

    cmds.len() - start
}
