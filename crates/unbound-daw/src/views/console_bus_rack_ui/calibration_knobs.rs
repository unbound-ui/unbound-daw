use std::f32::consts::PI;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::console_bus_rack_ui::copy::{
    COPY_LABEL_DOUBLE_CLICK_RESET, COPY_LABEL_FORMULA, COPY_LABEL_TAPE_SPEED, COPY_SECTION_KNOBS,
    COPY_SECTION_KNOBS_HINT, format_crosstalk_db, format_noise_floor_dbfs, format_percent_norm,
    format_signed_db, knob_label, tape_formula_label, tape_speed_label,
};
use crate::views::console_bus_rack_ui::state::{
    CALIBRATION_KNOBS_MAX_PRIMITIVES, CalibrationKnobId, ConsoleBusRackState, TapeSpeedSetting,
};
use crate::views::console_bus_rack_ui::theme_bridge::ConsoleBusRackColors;

const KNOB_START_ANGLE_RAD: f32 = 0.75 * PI;
const KNOB_SWEEP_RAD: f32 = 1.5 * PI;
const ARC_SEGMENTS: usize = 14;

fn arc_points(center: Vec2, radius: f32, start_norm: f32, end_norm: f32) -> Vec<Vec2> {
    let lo = start_norm.clamp(0.0, 1.0);
    let hi = end_norm.clamp(lo, 1.0);
    let steps = ((ARC_SEGMENTS as f32 * (hi - lo)).ceil() as usize).max(2);
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = lo + (hi - lo) * (i as f32 / steps as f32);
        let angle = KNOB_START_ANGLE_RAD + t * KNOB_SWEEP_RAD;
        pts.push(Vec2::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        ));
    }
    pts
}

fn format_knob_value(state: &ConsoleBusRackState, knob: CalibrationKnobId) -> String {
    match knob {
        CalibrationKnobId::CrosstalkAmount => format_crosstalk_db(state.crosstalk_norm),
        CalibrationKnobId::TapeNoiseLevel => format_noise_floor_dbfs(state.tape_noise_norm),
        CalibrationKnobId::BiasTrimDb => format_signed_db(state.bias_trim_db, -3.0, 3.0),
        CalibrationKnobId::InputDriveDb => format_signed_db(state.input_drive_db, -12.0, 12.0),
        CalibrationKnobId::OutputMakeupDb => format_signed_db(state.output_makeup_db, -12.0, 12.0),
        CalibrationKnobId::TransformerDepth => format_percent_norm(state.transformer_depth_norm),
    }
}

fn push_rotary_knob_card(
    state: &ConsoleBusRackState,
    knob: CalibrationKnobId,
    rect: Rect,
    colors: &ConsoleBusRackColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: ConsoleBusRackColors::draw2d(colors.card_bg),
        stroke: ConsoleBusRackColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + 8.0,
            rect.size.x - 16.0,
            16.0,
        ),
        knob_label(knob),
        10.5,
        ConsoleBusRackColors::draw2d(colors.text_primary),
    ));

    let norm = state.knob_normalized(knob);
    let dial_r = (rect.size.x * 0.21).clamp(18.0, 26.0);
    let arc_r = dial_r + 6.5;
    let center = Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + (rect.size.y * 0.44).clamp(52.0, 74.0),
    );

    cmds.push(Draw2dCommand::Polyline {
        points: arc_points(center, arc_r, 0.0, 1.0),
        color: ConsoleBusRackColors::draw2d(colors.meter_track),
        width: 3.0,
        closed: false,
        opacity: 0.9,
    });

    if norm > 0.01 {
        cmds.push(Draw2dCommand::Polyline {
            points: arc_points(center, arc_r, 0.0, norm),
            color: ConsoleBusRackColors::draw2d(if state.bypass_active {
                colors.text_disabled
            } else {
                colors.accent_primary
            }),
            width: 3.2,
            closed: false,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: dial_r,
        fill: ConsoleBusRackColors::draw2d(colors.overlay_bg),
        stroke: ConsoleBusRackColors::draw2d(colors.border_strong),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    let pointer_angle = KNOB_START_ANGLE_RAD + norm * KNOB_SWEEP_RAD;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(
            center.x + (dial_r * 0.28) * pointer_angle.cos(),
            center.y + (dial_r * 0.28) * pointer_angle.sin(),
        ),
        end: Vec2::new(
            center.x + (dial_r - 3.0) * pointer_angle.cos(),
            center.y + (dial_r - 3.0) * pointer_angle.sin(),
        ),
        color: ConsoleBusRackColors::draw2d(colors.text_primary),
        width: 2.2,
        opacity: 1.0,
    });

    let val_y = (center.y + arc_r + 8.0).min(rect.origin.y + rect.size.y - 42.0);
    let val_rect = Rect::new(rect.origin.x + 8.0, val_y, rect.size.x - 16.0, 20.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: val_rect,
        radii: [4.0; 4],
        fill: ConsoleBusRackColors::draw2d(colors.lcd_bg),
        stroke: ConsoleBusRackColors::draw2d(colors.lcd_border),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    let val_text = format_knob_value(state, knob);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            val_rect.origin.x + 6.0,
            val_rect.origin.y + 3.0,
            val_rect.size.x - 12.0,
            14.0,
        ),
        &val_text,
        10.0,
        ConsoleBusRackColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + rect.size.y - 18.0,
            rect.size.x - 16.0,
            13.0,
        ),
        COPY_LABEL_DOUBLE_CLICK_RESET,
        8.5,
        ConsoleBusRackColors::draw2d(colors.text_secondary),
    ));
}

pub fn push_calibration_knobs_commands(
    state: &ConsoleBusRackState,
    rect: Rect,
    colors: &ConsoleBusRackColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: ConsoleBusRackColors::draw2d(colors.panel_bg),
        stroke: ConsoleBusRackColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 140.0, 18.0),
        COPY_SECTION_KNOBS,
        12.0,
        ConsoleBusRackColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 154.0,
            rect.origin.y + 9.0,
            (rect.size.x - 166.0).max(200.0),
            16.0,
        ),
        COPY_SECTION_KNOBS_HINT,
        10.0,
        ConsoleBusRackColors::draw2d(colors.text_secondary),
    ));

    let pad_x = 12.0;
    let body_y = rect.origin.y + 30.0;
    let body_h = (rect.size.y - 38.0).max(120.0);
    let right_w = (rect.size.x * 0.22).clamp(192.0, 250.0);
    let knobs_area_w = (rect.size.x - pad_x * 2.0 - right_w - 10.0).max(360.0);
    let knob_gap = 8.0;
    let knob_w = ((knobs_area_w - knob_gap * 5.0) / 6.0).max(60.0);

    for (idx, knob) in CalibrationKnobId::ALL.iter().copied().enumerate() {
        let kx = rect.origin.x + pad_x + idx as f32 * (knob_w + knob_gap);
        let krect = Rect::new(kx, body_y, knob_w, body_h);
        push_rotary_knob_card(state, knob, krect, colors, cmds);
    }

    let speed_x = rect.origin.x + pad_x + knobs_area_w + 10.0;
    let speed_card = Rect::new(speed_x, body_y, right_w, body_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: speed_card,
        radii: [6.0; 4],
        fill: ConsoleBusRackColors::draw2d(colors.card_bg),
        stroke: ConsoleBusRackColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(speed_x + 10.0, body_y + 8.0, right_w - 20.0, 16.0),
        COPY_LABEL_TAPE_SPEED,
        10.5,
        ConsoleBusRackColors::draw2d(colors.text_primary),
    ));

    let btn_gap = 6.0;
    let btn_h = ((body_h - 74.0) / 3.0).clamp(22.0, 30.0);
    for (idx, speed) in TapeSpeedSetting::ALL.iter().copied().enumerate() {
        let selected = state.speed_ips == speed;
        let by = body_y + 28.0 + idx as f32 * (btn_h + btn_gap);
        let brect = Rect::new(speed_x + 10.0, by, right_w - 20.0, btn_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: brect,
            radii: [5.0; 4],
            fill: ConsoleBusRackColors::draw2d(if selected {
                colors.accent_primary
            } else {
                colors.panel_bg
            }),
            stroke: ConsoleBusRackColors::draw2d(if selected {
                colors.accent_primary
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                brect.origin.x + 10.0,
                brect.origin.y + 5.0,
                brect.size.x - 20.0,
                15.0,
            ),
            tape_speed_label(speed),
            10.0,
            ConsoleBusRackColors::draw2d(if selected {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
    }

    let formula_y = body_y + body_h - 32.0;
    let formula_rect = Rect::new(speed_x + 10.0, formula_y, right_w - 20.0, 24.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: formula_rect,
        radii: [4.0; 4],
        fill: ConsoleBusRackColors::draw2d(colors.lcd_bg),
        stroke: ConsoleBusRackColors::draw2d(colors.lcd_border),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    let formula_text = format!(
        "{}：{}",
        COPY_LABEL_FORMULA,
        tape_formula_label(state.formula_tag)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            formula_rect.origin.x + 8.0,
            formula_rect.origin.y + 5.0,
            formula_rect.size.x - 16.0,
            14.0,
        ),
        &formula_text,
        9.5,
        ConsoleBusRackColors::draw2d(colors.lcd_digits),
    ));

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= CALIBRATION_KNOBS_MAX_PRIMITIVES);
    count
}
