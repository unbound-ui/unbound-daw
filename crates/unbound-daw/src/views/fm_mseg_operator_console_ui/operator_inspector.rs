use std::f32::consts::TAU;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::fm_mseg_operator_console_ui::copy::{
    COPY_FREQ_FIXED, COPY_FREQ_RATIO, COPY_LABEL_DAMPING, COPY_LABEL_DETUNE, COPY_LABEL_FEEDBACK,
    COPY_LABEL_KEY_TRACK, COPY_LABEL_VELOCITY, COPY_LABEL_WAVE_PREVIEW, COPY_SECTION_OPERATOR,
    format_detune_zh, format_feedback_zh, format_fixed_hz_zh, format_operator_badge_zh,
    format_percent_zh, format_ratio_zh, format_waveform_btn_zh, mod_mode_zh,
};
use crate::views::fm_mseg_operator_console_ui::state::{
    ConsoleModMode, FM_CONSOLE_DETUNE_LIMIT_CENTS, FM_CONSOLE_FEEDBACK_LIMIT, FM_CONSOLE_RATIO_MAX,
    FM_CONSOLE_RATIO_MIN, FmConsoleIntent, FmConsoleLayout, FmMsegOperatorConsoleState,
};
use crate::views::fm_mseg_operator_console_ui::theme_binding::FmConsoleThemeColors;
use crate::views::studio_theme::palette::Rgba8;

pub fn push_operator_inspector(
    cmds: &mut Vec<Draw2dCommand>,
    state: &FmMsegOperatorConsoleState,
    layout: &FmConsoleLayout,
    colors: &FmConsoleThemeColors,
) {
    let panel = layout.operator_panel_rect;
    let op = state.operator;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 140.0, 18.0),
        COPY_SECTION_OPERATOR,
        12.5,
        FmConsoleThemeColors::draw2d(colors.text_primary),
    ));

    let badge_bg = if op.enabled {
        colors.status_success
    } else {
        colors.card_bg
    };
    let badge_fg = colors.best_readable_text_on(badge_bg);
    let badge_rect = Rect::new(
        panel.origin.x + panel.size.x - 134.0,
        panel.origin.y + 6.0,
        122.0,
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [5.0; 4],
        fill: FmConsoleThemeColors::draw2d(badge_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.control_border),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 3.0,
            106.0,
            16.0,
        ),
        format_operator_badge_zh(op.operator_index, op.enabled),
        10.0,
        FmConsoleThemeColors::draw2d(badge_fg),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.op_waveform_btn,
        radii: [6.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.card_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.op_waveform_btn.origin.x + 10.0,
            layout.op_waveform_btn.origin.y + 6.0,
            (layout.op_waveform_btn.size.x - 20.0).max(40.0),
            16.0,
        ),
        format_waveform_btn_zh(op.waveform_index),
        11.0,
        FmConsoleThemeColors::draw2d(colors.text_primary),
    ));

    for (idx, mode) in ConsoleModMode::ALL.iter().enumerate() {
        let pill = layout.op_mod_mode_pills[idx];
        let active = op.mod_mode == *mode;
        let fill = if active {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let fg = if active {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill,
            radii: [5.0; 4],
            fill: FmConsoleThemeColors::draw2d(fill),
            stroke: FmConsoleThemeColors::draw2d(if active {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pill.origin.x + 6.0,
                pill.origin.y + 5.0,
                (pill.size.x - 12.0).max(20.0),
                16.0,
            ),
            mod_mode_zh(*mode),
            10.5,
            FmConsoleThemeColors::draw2d(fg),
        ));
    }

    let freq_label = if op.fixed_freq_mode {
        COPY_FREQ_FIXED
    } else {
        COPY_FREQ_RATIO
    };
    let freq_bg = if op.fixed_freq_mode {
        colors.status_warning
    } else {
        colors.selection_fill
    };
    let freq_fg = colors.best_readable_text_on(freq_bg);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.op_freq_mode_btn,
        radii: [5.0; 4],
        fill: FmConsoleThemeColors::draw2d(freq_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.op_freq_mode_btn.origin.x + 10.0,
            layout.op_freq_mode_btn.origin.y + 5.0,
            layout.op_freq_mode_btn.size.x - 20.0,
            16.0,
        ),
        freq_label,
        10.5,
        FmConsoleThemeColors::draw2d(freq_fg),
    ));

    let primary_readout = if op.fixed_freq_mode {
        format_fixed_hz_zh(op.fixed_hz)
    } else {
        format_ratio_zh(op.ratio)
    };
    let lcd_rect = Rect::new(
        layout.op_freq_mode_btn.origin.x + layout.op_freq_mode_btn.size.x + 8.0,
        layout.op_freq_mode_btn.origin.y,
        (panel.origin.x + panel.size.x
            - 12.0
            - (layout.op_freq_mode_btn.origin.x + layout.op_freq_mode_btn.size.x + 8.0))
            .max(80.0),
        26.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lcd_rect,
        radii: [5.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.lcd_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lcd_rect.origin.x + 10.0,
            lcd_rect.origin.y + 5.0,
            (lcd_rect.size.x - 20.0).max(40.0),
            16.0,
        ),
        primary_readout.clone(),
        11.0,
        FmConsoleThemeColors::draw2d(colors.lcd_digits),
    ));

    let ratio_norm = ((op.ratio - FM_CONSOLE_RATIO_MIN)
        / (FM_CONSOLE_RATIO_MAX - FM_CONSOLE_RATIO_MIN))
        .clamp(0.0, 1.0);
    push_unipolar_slider(
        cmds,
        layout.op_ratio_track,
        freq_label,
        &primary_readout,
        ratio_norm,
        colors.accent_primary,
        colors,
    );

    let detune_norm = (op.detune_cents / FM_CONSOLE_DETUNE_LIMIT_CENTS).clamp(-1.0, 1.0);
    push_bipolar_slider(
        cmds,
        layout.op_detune_track,
        COPY_LABEL_DETUNE,
        &format_detune_zh(op.detune_cents),
        detune_norm,
        colors.waveform_peak,
        colors,
    );

    let fb_norm = (op.self_feedback / FM_CONSOLE_FEEDBACK_LIMIT).clamp(-1.0, 1.0);
    let fb_color = if op.self_feedback.abs() > 3.0 {
        colors.status_warning
    } else {
        colors.status_success
    };
    push_bipolar_slider(
        cmds,
        layout.op_feedback_track,
        COPY_LABEL_FEEDBACK,
        &format_feedback_zh(op.self_feedback),
        fb_norm,
        fb_color,
        colors,
    );

    push_unipolar_slider(
        cmds,
        layout.op_damping_track,
        COPY_LABEL_DAMPING,
        &format_percent_zh(op.feedback_damping),
        op.feedback_damping,
        colors.accent_hover,
        colors,
    );

    push_unipolar_slider(
        cmds,
        layout.op_velocity_track,
        COPY_LABEL_VELOCITY,
        &format_percent_zh(op.velocity_sensitivity),
        op.velocity_sensitivity,
        colors.channel_accents[1],
        colors,
    );

    push_unipolar_slider(
        cmds,
        layout.op_key_track,
        COPY_LABEL_KEY_TRACK,
        &format_percent_zh(op.key_tracking),
        op.key_tracking,
        colors.channel_accents[3],
        colors,
    );

    push_waveform_preview(cmds, layout.op_wave_preview_rect, op.waveform_index, colors);
}

#[must_use]
pub fn hit_test_operator_inspector(layout: &FmConsoleLayout, pos: Vec2) -> Option<FmConsoleIntent> {
    if FmConsoleLayout::rect_contains(layout.op_waveform_btn, pos) {
        return Some(FmConsoleIntent::CycleOperatorWaveform);
    }
    for (idx, pill) in layout.op_mod_mode_pills.iter().enumerate() {
        if FmConsoleLayout::rect_contains(*pill, pos) {
            return Some(FmConsoleIntent::SetOperatorModMode(
                ConsoleModMode::ALL[idx],
            ));
        }
    }
    if FmConsoleLayout::rect_contains(layout.op_freq_mode_btn, pos) {
        return Some(FmConsoleIntent::ToggleOperatorFreqMode);
    }

    if FmConsoleLayout::rect_contains(
        FmConsoleLayout::expand_rect(layout.op_ratio_track, 4.0, 8.0),
        pos,
    ) {
        let norm = FmConsoleLayout::norm_x(layout.op_ratio_track, pos.x);
        let ratio = FM_CONSOLE_RATIO_MIN + norm * (FM_CONSOLE_RATIO_MAX - FM_CONSOLE_RATIO_MIN);
        return Some(FmConsoleIntent::SetOperatorRatio(ratio));
    }
    if FmConsoleLayout::rect_contains(
        FmConsoleLayout::expand_rect(layout.op_detune_track, 4.0, 8.0),
        pos,
    ) {
        let norm = FmConsoleLayout::norm_x(layout.op_detune_track, pos.x);
        let cents = (norm * 2.0 - 1.0) * FM_CONSOLE_DETUNE_LIMIT_CENTS;
        return Some(FmConsoleIntent::SetOperatorDetuneCents(cents));
    }
    if FmConsoleLayout::rect_contains(
        FmConsoleLayout::expand_rect(layout.op_feedback_track, 4.0, 8.0),
        pos,
    ) {
        let norm = FmConsoleLayout::norm_x(layout.op_feedback_track, pos.x);
        let fb = (norm * 2.0 - 1.0) * FM_CONSOLE_FEEDBACK_LIMIT;
        return Some(FmConsoleIntent::SetOperatorFeedback(fb));
    }
    if FmConsoleLayout::rect_contains(
        FmConsoleLayout::expand_rect(layout.op_damping_track, 4.0, 8.0),
        pos,
    ) {
        let norm = FmConsoleLayout::norm_x(layout.op_damping_track, pos.x);
        return Some(FmConsoleIntent::SetOperatorFeedbackDamping(norm));
    }
    None
}

fn push_unipolar_slider(
    cmds: &mut Vec<Draw2dCommand>,
    track: Rect,
    label: &str,
    value_text: &str,
    norm: f32,
    accent: Rgba8,
    colors: &FmConsoleThemeColors,
) {
    let clamped = norm.clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            track.origin.x,
            track.origin.y - 18.0,
            track.size.x * 0.55,
            15.0,
        ),
        label,
        10.5,
        FmConsoleThemeColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            track.origin.x + track.size.x * 0.55,
            track.origin.y - 18.0,
            track.size.x * 0.45,
            15.0,
        ),
        value_text,
        10.5,
        FmConsoleThemeColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [4.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.meter_track_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    let fill_w = (track.size.x * clamped).max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track.origin.x, track.origin.y, fill_w, track.size.y),
        radii: [4.0; 4],
        fill: FmConsoleThemeColors::draw2d(accent),
        stroke: FmConsoleThemeColors::draw2d(accent),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let thumb_x =
        (track.origin.x + fill_w).clamp(track.origin.x + 4.0, track.origin.x + track.size.x - 4.0);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(thumb_x, track.origin.y + track.size.y * 0.5),
        radius: 5.0,
        fill: FmConsoleThemeColors::draw2d(colors.text_primary),
        stroke: FmConsoleThemeColors::draw2d(colors.focus_ring),
        stroke_width: 1.1,
        opacity: 1.0,
    });
}

fn push_bipolar_slider(
    cmds: &mut Vec<Draw2dCommand>,
    track: Rect,
    label: &str,
    value_text: &str,
    bipolar: f32,
    accent: Rgba8,
    colors: &FmConsoleThemeColors,
) {
    let clamped = bipolar.clamp(-1.0, 1.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            track.origin.x,
            track.origin.y - 18.0,
            track.size.x * 0.55,
            15.0,
        ),
        label,
        10.5,
        FmConsoleThemeColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            track.origin.x + track.size.x * 0.55,
            track.origin.y - 18.0,
            track.size.x * 0.45,
            15.0,
        ),
        value_text,
        10.5,
        FmConsoleThemeColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [4.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.meter_track_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    let mid_x = track.origin.x + track.size.x * 0.5;
    let delta_w = (track.size.x * 0.5) * clamped.abs();
    let fill_x = if clamped >= 0.0 {
        mid_x
    } else {
        mid_x - delta_w
    };
    if delta_w >= 1.0 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                fill_x,
                track.origin.y + 1.0,
                delta_w,
                (track.size.y - 2.0).max(2.0),
            ),
            fill: FmConsoleThemeColors::draw2d(accent),
            stroke: FmConsoleThemeColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(mid_x, track.origin.y),
        end: Vec2::new(mid_x, track.origin.y + track.size.y),
        color: FmConsoleThemeColors::draw2d(colors.border_strong),
        width: 1.0,
        opacity: 1.0,
    });
    let thumb_x = (mid_x + clamped * track.size.x * 0.5)
        .clamp(track.origin.x + 4.0, track.origin.x + track.size.x - 4.0);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(thumb_x, track.origin.y + track.size.y * 0.5),
        radius: 5.0,
        fill: FmConsoleThemeColors::draw2d(colors.text_primary),
        stroke: FmConsoleThemeColors::draw2d(colors.focus_ring),
        stroke_width: 1.1,
        opacity: 1.0,
    });
}

fn push_waveform_preview(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    waveform_index: u8,
    colors: &FmConsoleThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.canvas_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 8.0, rect.origin.y + 4.0, 120.0, 14.0),
        COPY_LABEL_WAVE_PREVIEW,
        9.5,
        FmConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    let mid_y = rect.origin.y + 18.0 + (rect.size.y - 24.0) * 0.5;
    let amp = ((rect.size.y - 28.0) * 0.42).max(6.0);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(rect.origin.x + 8.0, mid_y),
        end: Vec2::new(rect.origin.x + rect.size.x - 8.0, mid_y),
        color: FmConsoleThemeColors::draw2d(colors.grid_beat),
        width: 0.8,
        opacity: 0.65,
    });

    let sample_count = 48_usize;
    let mut pts = Vec::with_capacity(sample_count);
    let inner_w = (rect.size.x - 16.0).max(20.0);
    for idx in 0..sample_count {
        let phase = (idx as f32) / ((sample_count - 1) as f32);
        let y_val = sample_operator_waveform(waveform_index, phase);
        let x = rect.origin.x + 8.0 + phase * inner_w;
        let y = mid_y - y_val * amp;
        pts.push(Vec2::new(x, y));
    }

    cmds.push(Draw2dCommand::Polyline {
        points: pts,
        color: FmConsoleThemeColors::draw2d(colors.waveform_peak),
        width: 1.8,
        closed: false,
        opacity: 1.0,
    });
}

fn sample_operator_waveform(waveform_index: u8, phase: f32) -> f32 {
    let p = phase.rem_euclid(1.0);
    match waveform_index % 8 {
        0 => (p * TAU).sin(),
        1 => 1.0 - 2.0 * p,
        2 => {
            if p < 0.5 {
                0.85
            } else {
                -0.85
            }
        }
        3 => {
            if p < 0.25 {
                4.0 * p
            } else if p < 0.75 {
                2.0 - 4.0 * p
            } else {
                4.0 * p - 4.0
            }
        }
        4 => (p * TAU).sin().max(0.0),
        5 => (p * TAU).sin().abs(),
        6 => ((p * TAU).sin() + 0.5 * (2.0 * p * TAU).sin()) * 0.66,
        _ => ((p * TAU).sin() + 0.35 * (3.0 * p * TAU).sin()) * 0.74,
    }
}
