use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::hardware_surface_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BANK_NEXT, COPY_BANK_PREV, COPY_CALIBRATED,
    COPY_CALIBRATION_MAX, COPY_CALIBRATION_MIN, COPY_CALIBRATION_START, COPY_CALIBRATION_SWEEP,
    COPY_CALIBRATION_TITLE, COPY_CALIBRATION_UNITY, COPY_DEZIPPER_TITLE, COPY_FOOTER_HINT,
    COPY_LED_MUTE, COPY_LED_REC, COPY_LED_SOLO, COPY_MATRIX_TITLE, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_SCRIBBLE_TITLE, COPY_SMOOTHING_LABEL, COPY_STATUS_OFFLINE,
    COPY_STATUS_ONLINE, COPY_TAKEOVER_LABEL, COPY_TOUCHED, COPY_UNCALIBRATED,
    calibration_step_label_zh, format_bank_range_zh, format_fader_db_zh, format_rtt_ms_zh,
    format_smoothing_ms_zh, format_strip_index_zh, protocol_tab_label_zh, takeover_mode_label_zh,
};
use crate::views::hardware_surface_ui::layout::HardwareSurfaceLayout;
use crate::views::hardware_surface_ui::state::{
    CalibrationStep, Draw2dFrameOutput, HARDWARE_SURFACE_STRIP_COUNT,
    HARDWARE_SURFACE_UI_MAX_PRIMITIVES, HardwareSurfaceUiSnapshot, HardwareUiProtocolTab,
    SMOOTHING_MAX_MS, SMOOTHING_MIN_MS,
};
use crate::views::hardware_surface_ui::theme_bridge::HardwareSurfaceColors;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::DawThemeId;

const fn canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_HARDWARE_SURFACE_UI_ROOT: u64 = canvas_key("daw_hardware_surface_ui_root");
pub const KEY_HARDWARE_SURFACE_UI_CANVAS: u64 = canvas_key("daw_hardware_surface_ui_canvas");

#[must_use]
pub fn render_draw2d_frame(
    state: &HardwareSurfaceUiSnapshot,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> Draw2dFrameOutput {
    let layout = HardwareSurfaceLayout::compute(viewport_w, viewport_h);
    let colors = HardwareSurfaceColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(384);

    push_rect(
        &mut cmds,
        layout.root_rect,
        0.0,
        colors.canvas_bg,
        colors.canvas_bg,
        0.0,
    );
    push_header(&mut cmds, state, &layout, &colors);
    push_scribble_strip(&mut cmds, state, &layout, &colors);
    push_mapping_matrix(&mut cmds, state, &layout, &colors);
    push_calibration_card(&mut cmds, state, &layout, &colors);
    push_dezipper_card(&mut cmds, state, &layout, &colors);
    push_footer(&mut cmds, &layout, &colors);

    cmds.truncate(HARDWARE_SURFACE_UI_MAX_PRIMITIVES);
    let primitive_count = cmds.len();
    Draw2dFrameOutput {
        theme_id,
        viewport_w: layout.root_rect.size.x,
        viewport_h: layout.root_rect.size.y,
        primitive_count,
        commands: cmds,
    }
}

pub fn build_hardware_surface_view(
    state: &HardwareSurfaceUiSnapshot,
    theme_id: DawThemeId,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let output = render_draw2d_frame(state, theme_id, viewport_size.x, viewport_size.y);
    let colors = HardwareSurfaceColors::for_theme(theme_id);
    let count = output.primitive_count;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(output.viewport_w))
        .height(Dim::px(output.viewport_h))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_HARDWARE_SURFACE_UI_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_HARDWARE_SURFACE_UI_CANVAS,
            Some(Vec2::new(output.viewport_w, output.viewport_h)),
            output.commands,
        );
        root.declare_semantic(KEY_HARDWARE_SURFACE_UI_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_HARDWARE_SURFACE_UI_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    count
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HardwareSurfaceUiSnapshot,
    layout: &HardwareSurfaceLayout,
    colors: &HardwareSurfaceColors,
) {
    let r = layout.header_rect;
    push_rect(cmds, r, 8.0, colors.panel_bg, colors.border_subtle, 1.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 14.0, r.origin.y + 8.0, 224.0, 20.0),
        COPY_PANEL_TITLE,
        14.0,
        HardwareSurfaceColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 14.0, r.origin.y + 30.0, 232.0, 16.0),
        COPY_PANEL_SUBTITLE,
        9.5,
        HardwareSurfaceColors::draw2d(colors.text_secondary),
    ));

    let tabs = [
        HardwareUiProtocolTab::Mcu,
        HardwareUiProtocolTab::Hui,
        HardwareUiProtocolTab::Osc11,
    ];
    for (idx, rect) in layout.tab_rects.iter().enumerate() {
        let active = state.active_tab == tabs[idx];
        push_rect(
            cmds,
            *rect,
            6.0,
            if active {
                colors.selection_fill
            } else {
                colors.card_bg
            },
            if active {
                colors.selection_border
            } else {
                colors.control_border
            },
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 10.0,
                rect.origin.y + 6.0,
                rect.size.x - 20.0,
                16.0,
            ),
            protocol_tab_label_zh(tabs[idx]),
            10.5,
            HardwareSurfaceColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.text_primary
            }),
        ));
    }

    let hb = layout.heartbeat_badge_rect;
    push_rect(
        cmds,
        hb,
        6.0,
        if state.connected {
            colors.status_success_soft
        } else {
            colors.status_warning_soft
        },
        if state.connected {
            colors.status_success
        } else {
            colors.status_warning
        },
        1.0,
    );
    push_dot(
        cmds,
        Vec2::new(hb.origin.x + 12.0, hb.origin.y + hb.size.y * 0.5),
        4.0,
        if state.connected {
            colors.status_success
        } else {
            colors.status_error
        },
    );
    let badge_text = if state.connected {
        format!(
            "{} · {}",
            COPY_STATUS_ONLINE,
            format_rtt_ms_zh(state.hui_ping_rtt_ms)
        )
    } else {
        COPY_STATUS_OFFLINE.to_string()
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            hb.origin.x + 22.0,
            hb.origin.y + 7.0,
            hb.size.x - 28.0,
            14.0,
        ),
        &badge_text,
        9.0,
        HardwareSurfaceColors::draw2d(colors.text_primary),
    ));

    push_button(cmds, layout.bank_prev_rect, COPY_BANK_PREV, false, colors);
    push_rect(
        cmds,
        layout.bank_readout_rect,
        6.0,
        colors.card_bg,
        colors.border_subtle,
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.bank_readout_rect.origin.x + 8.0,
            layout.bank_readout_rect.origin.y + 7.0,
            layout.bank_readout_rect.size.x - 16.0,
            14.0,
        ),
        &format_bank_range_zh(state.bank_offset),
        9.5,
        HardwareSurfaceColors::draw2d(colors.text_primary),
    ));
    push_button(cmds, layout.bank_next_rect, COPY_BANK_NEXT, false, colors);
}

fn push_scribble_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HardwareSurfaceUiSnapshot,
    layout: &HardwareSurfaceLayout,
    colors: &HardwareSurfaceColors,
) {
    let r = layout.scribble_rect;
    push_rect(cmds, r, 8.0, colors.lcd_bg, colors.border_subtle, 1.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 12.0, r.origin.y + 4.0, 220.0, 14.0),
        COPY_SCRIBBLE_TITLE,
        9.5,
        HardwareSurfaceColors::draw2d(colors.text_secondary),
    ));

    for (idx, cell) in layout.scribble_cell_rects.iter().enumerate() {
        let strip = state.strips.get(idx);
        let selected = strip.is_some_and(|s| s.strip_index == state.selected_strip);
        push_rect(
            cmds,
            *cell,
            4.0,
            colors.lcd_cell_bg,
            if selected {
                colors.selection_border
            } else {
                colors.border_subtle
            },
            1.0,
        );
        let upper = strip.map_or("--", |s| s.scribble_upper.as_str());
        let lower = strip.map_or("--", |s| s.scribble_lower.as_str());
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cell.origin.x + 6.0,
                cell.origin.y + 4.0,
                cell.size.x - 12.0,
                14.0,
            ),
            upper,
            10.0,
            HardwareSurfaceColors::draw2d(colors.lcd_text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cell.origin.x + 6.0,
                cell.origin.y + 20.0,
                cell.size.x - 12.0,
                14.0,
            ),
            lower,
            9.5,
            HardwareSurfaceColors::draw2d(colors.lcd_text_value),
        ));
    }
}

fn push_mapping_matrix(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HardwareSurfaceUiSnapshot,
    layout: &HardwareSurfaceLayout,
    colors: &HardwareSurfaceColors,
) {
    let r = layout.matrix_rect;
    push_rect(cmds, r, 8.0, colors.panel_bg, colors.border_subtle, 1.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 12.0, r.origin.y + 6.0, 220.0, 16.0),
        COPY_MATRIX_TITLE,
        10.5,
        HardwareSurfaceColors::draw2d(colors.text_secondary),
    ));

    for idx in 0..HARDWARE_SURFACE_STRIP_COUNT {
        let strip_rect = layout.strip_rects[idx];
        let track_rect = layout.fader_track_rects[idx];
        let strip = state.strips.get(idx);
        let selected = strip.is_some_and(|s| s.strip_index == state.selected_strip);

        push_rect(
            cmds,
            strip_rect,
            6.0,
            if selected {
                colors.selection_fill
            } else {
                colors.card_bg
            },
            if selected {
                colors.selection_border
            } else {
                colors.border_subtle
            },
            if selected { 1.5 } else { 1.0 },
        );

        let idx_label = format_strip_index_zh(idx as u8);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip_rect.origin.x + 8.0,
                strip_rect.origin.y + 6.0,
                strip_rect.size.x - 16.0,
                14.0,
            ),
            &idx_label,
            9.5,
            HardwareSurfaceColors::draw2d(if selected {
                colors.accent_primary
            } else {
                colors.text_secondary
            }),
        ));

        let track_name = strip.map_or("--", |s| s.mapped_track_name.as_str());
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip_rect.origin.x + 8.0,
                strip_rect.origin.y + 20.0,
                strip_rect.size.x - 16.0,
                14.0,
            ),
            track_name,
            9.5,
            HardwareSurfaceColors::draw2d(colors.text_primary),
        ));

        push_rect(
            cmds,
            track_rect,
            4.0,
            colors.meter_bg,
            colors.border_subtle,
            1.0,
        );

        let unity_y = track_rect.origin.y + track_rect.size.y * 0.25;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(track_rect.origin.x - 10.0, unity_y),
            end: Vec2::new(track_rect.origin.x + track_rect.size.x + 10.0, unity_y),
            color: HardwareSurfaceColors::draw2d(colors.border_strong),
            width: 1.0,
            opacity: 1.0,
        });

        let norm = strip.map_or(0.0, |s| {
            if s.fader_normalized.is_finite() {
                s.fader_normalized.clamp(0.0, 1.0)
            } else {
                0.0
            }
        });
        let fill_h = (track_rect.size.y - 4.0) * norm;
        if fill_h > 1.0 {
            push_rect(
                cmds,
                Rect::new(
                    track_rect.origin.x + 2.0,
                    track_rect.origin.y + track_rect.size.y - 2.0 - fill_h,
                    track_rect.size.x - 4.0,
                    fill_h,
                ),
                3.0,
                if strip.is_some_and(|s| s.touched) {
                    colors.status_warning
                } else {
                    colors.accent_primary
                },
                colors.accent_primary,
                0.0,
            );
        }

        let cap_y = track_rect.origin.y + (track_rect.size.y - 14.0) * (1.0 - norm);
        push_rect(
            cmds,
            Rect::new(
                track_rect.origin.x - 7.0,
                cap_y,
                track_rect.size.x + 14.0,
                14.0,
            ),
            3.0,
            colors.panel_bg,
            if strip.is_some_and(|s| s.touched) {
                colors.status_warning
            } else {
                colors.border_strong
            },
            1.2,
        );

        let db_y = track_rect.origin.y + track_rect.size.y + 6.0;
        let db_text = format_fader_db_zh(norm);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip_rect.origin.x + 6.0,
                db_y,
                strip_rect.size.x - 12.0,
                13.0,
            ),
            &db_text,
            9.0,
            HardwareSurfaceColors::draw2d(colors.text_secondary),
        ));

        let led_y = db_y + 20.0;
        let led_specs = [
            (
                COPY_LED_MUTE,
                strip.is_some_and(|s| s.mute_led),
                colors.status_warning,
            ),
            (
                COPY_LED_SOLO,
                strip.is_some_and(|s| s.solo_led),
                colors.meter_green,
            ),
            (
                COPY_LED_REC,
                strip.is_some_and(|s| s.rec_led),
                colors.status_error,
            ),
        ];
        let step_x = (strip_rect.size.x - 16.0) / 3.0;
        for (l_idx, (label, active, active_color)) in led_specs.iter().enumerate() {
            let cx = strip_rect.origin.x + 8.0 + step_x * (l_idx as f32 + 0.5);
            push_dot(
                cmds,
                Vec2::new(cx, led_y),
                4.5,
                if *active {
                    *active_color
                } else {
                    colors.led_inactive
                },
            );
            cmds.push(Draw2dCommand::text(
                Rect::new(cx - 6.0, led_y + 6.0, 14.0, 12.0),
                label,
                8.5,
                HardwareSurfaceColors::draw2d(colors.text_secondary),
            ));
        }

        let status_label = if strip.is_some_and(|s| s.touched) {
            COPY_TOUCHED
        } else if strip.is_some_and(|s| s.calibrated) {
            COPY_CALIBRATED
        } else {
            COPY_UNCALIBRATED
        };
        let status_color = if strip.is_some_and(|s| s.touched) {
            colors.status_warning
        } else if strip.is_some_and(|s| s.calibrated) {
            colors.status_success
        } else {
            colors.text_disabled
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip_rect.origin.x + 6.0,
                strip_rect.origin.y + strip_rect.size.y - 16.0,
                strip_rect.size.x - 12.0,
                12.0,
            ),
            status_label,
            8.5,
            HardwareSurfaceColors::draw2d(status_color),
        ));
    }
}

fn push_calibration_card(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HardwareSurfaceUiSnapshot,
    layout: &HardwareSurfaceLayout,
    colors: &HardwareSurfaceColors,
) {
    let r = layout.calibration_card_rect;
    push_rect(cmds, r, 8.0, colors.panel_bg, colors.border_subtle, 1.0);
    let title = format!(
        "{} · {}",
        COPY_CALIBRATION_TITLE,
        format_strip_index_zh(state.selected_strip)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 16.0, r.origin.y + 12.0, r.size.x - 32.0, 18.0),
        &title,
        12.0,
        HardwareSurfaceColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 16.0, r.origin.y + 34.0, r.size.x - 32.0, 16.0),
        calibration_step_label_zh(state.calibration_step),
        10.0,
        HardwareSurfaceColors::draw2d(if state.calibration_step == CalibrationStep::Verified {
            colors.status_success
        } else {
            colors.text_secondary
        }),
    ));

    let ruler = layout.calibration_ruler_rect;
    push_rect(cmds, ruler, 6.0, colors.meter_bg, colors.border_subtle, 1.0);
    let marks = [
        (
            0.05,
            matches!(
                state.calibration_step,
                CalibrationStep::CaptureUnity0dB
                    | CalibrationStep::CaptureTopMax
                    | CalibrationStep::Verified
            ),
        ),
        (
            0.75,
            matches!(
                state.calibration_step,
                CalibrationStep::CaptureTopMax | CalibrationStep::Verified
            ),
        ),
        (
            0.95,
            matches!(state.calibration_step, CalibrationStep::Verified),
        ),
    ];
    for (ratio, done) in marks {
        let mx = ruler.origin.x + ruler.size.x * ratio;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(mx, ruler.origin.y),
            end: Vec2::new(mx, ruler.origin.y + ruler.size.y),
            color: HardwareSurfaceColors::draw2d(if done {
                colors.status_success
            } else {
                colors.border_strong
            }),
            width: 2.0,
            opacity: 1.0,
        });
        push_dot(
            cmds,
            Vec2::new(mx, ruler.origin.y + ruler.size.y * 0.5),
            5.0,
            if done {
                colors.status_success
            } else {
                colors.accent_primary
            },
        );
    }

    push_button(
        cmds,
        layout.calibration_start_rect,
        COPY_CALIBRATION_START,
        state.calibration_step == CalibrationStep::CaptureBottomMin,
        colors,
    );
    push_button(
        cmds,
        layout.calibration_min_rect,
        COPY_CALIBRATION_MIN,
        state.calibration_step == CalibrationStep::CaptureBottomMin,
        colors,
    );
    push_button(
        cmds,
        layout.calibration_unity_rect,
        COPY_CALIBRATION_UNITY,
        state.calibration_step == CalibrationStep::CaptureUnity0dB,
        colors,
    );
    push_button(
        cmds,
        layout.calibration_max_rect,
        COPY_CALIBRATION_MAX,
        state.calibration_step == CalibrationStep::CaptureTopMax,
        colors,
    );
    push_button(
        cmds,
        layout.calibration_sweep_rect,
        COPY_CALIBRATION_SWEEP,
        false,
        colors,
    );
}

fn push_dezipper_card(
    cmds: &mut Vec<Draw2dCommand>,
    state: &HardwareSurfaceUiSnapshot,
    layout: &HardwareSurfaceLayout,
    colors: &HardwareSurfaceColors,
) {
    let r = layout.dezipper_card_rect;
    push_rect(cmds, r, 8.0, colors.panel_bg, colors.border_subtle, 1.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 16.0, r.origin.y + 12.0, r.size.x - 32.0, 18.0),
        COPY_DEZIPPER_TITLE,
        12.0,
        HardwareSurfaceColors::draw2d(colors.text_primary),
    ));

    let label = format!(
        "{}：{}",
        COPY_SMOOTHING_LABEL,
        format_smoothing_ms_zh(state.smoothing_time_ms)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 16.0, r.origin.y + 36.0, r.size.x - 32.0, 16.0),
        &label,
        10.0,
        HardwareSurfaceColors::draw2d(colors.text_secondary),
    ));

    let slider = layout.smoothing_slider_rect;
    push_rect(
        cmds,
        slider,
        6.0,
        colors.meter_bg,
        colors.border_subtle,
        1.0,
    );
    let safe_ms = if state.smoothing_time_ms.is_finite() {
        state
            .smoothing_time_ms
            .clamp(SMOOTHING_MIN_MS, SMOOTHING_MAX_MS)
    } else {
        20.0
    };
    let ratio = (safe_ms - SMOOTHING_MIN_MS) / (SMOOTHING_MAX_MS - SMOOTHING_MIN_MS);
    let fill_w = (slider.size.x * ratio).max(4.0);
    push_rect(
        cmds,
        Rect::new(slider.origin.x, slider.origin.y, fill_w, slider.size.y),
        6.0,
        colors.accent_primary,
        colors.accent_primary,
        0.0,
    );
    push_dot(
        cmds,
        Vec2::new(
            slider.origin.x + fill_w,
            slider.origin.y + slider.size.y * 0.5,
        ),
        7.0,
        colors.text_on_accent,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 16.0, r.origin.y + 88.0, r.size.x - 32.0, 14.0),
        COPY_TAKEOVER_LABEL,
        9.5,
        HardwareSurfaceColors::draw2d(colors.text_secondary),
    ));

    for (idx, rect) in layout.takeover_mode_rects.iter().enumerate() {
        let active = state.takeover_mode_index == idx as u8;
        push_button(
            cmds,
            *rect,
            takeover_mode_label_zh(idx as u8),
            active,
            colors,
        );
    }
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    layout: &HardwareSurfaceLayout,
    colors: &HardwareSurfaceColors,
) {
    let r = layout.footer_rect;
    push_rect(cmds, r, 6.0, colors.panel_bg, colors.border_subtle, 1.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 12.0, r.origin.y + 7.0, r.size.x - 24.0, 14.0),
        COPY_FOOTER_HINT,
        9.5,
        HardwareSurfaceColors::draw2d(colors.text_secondary),
    ));
}

fn push_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    colors: &HardwareSurfaceColors,
) {
    push_rect(
        cmds,
        rect,
        6.0,
        if active {
            colors.selection_fill
        } else {
            colors.card_bg
        },
        if active {
            colors.selection_border
        } else {
            colors.control_border
        },
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 7.0,
            rect.size.x - 12.0,
            15.0,
        ),
        label,
        9.5,
        HardwareSurfaceColors::draw2d(if active {
            colors.accent_primary
        } else {
            colors.text_primary
        }),
    ));
}

fn push_rect(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radius: f32,
    fill: Rgba8,
    stroke: Rgba8,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill: HardwareSurfaceColors::draw2d(fill),
        stroke: HardwareSurfaceColors::draw2d(stroke),
        stroke_width,
        opacity: 1.0,
    });
}

fn push_dot(cmds: &mut Vec<Draw2dCommand>, center: Vec2, radius: f32, fill: Rgba8) {
    cmds.push(Draw2dCommand::Circle {
        center,
        radius,
        fill: HardwareSurfaceColors::draw2d(fill),
        stroke: HardwareSurfaceColors::draw2d(fill),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}
