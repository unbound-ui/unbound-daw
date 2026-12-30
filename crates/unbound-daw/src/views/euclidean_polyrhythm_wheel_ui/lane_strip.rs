use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::euclidean_polyrhythm_wheel_ui::copy::{
    COPY_BTN_MUTE, COPY_BTN_SOLO, COPY_LBL_LANE_LIST, COPY_LBL_LANE_PARAMS, COPY_LBL_MICRO_TIMING,
    COPY_LBL_PITCH, COPY_LBL_PROB_CURVE, COPY_LBL_PROBABILITY, COPY_LBL_PULSES, COPY_LBL_RATCHET,
    COPY_LBL_RATIO, COPY_LBL_ROTATION, COPY_LBL_STEP_SHORT, COPY_LBL_STEPS,
};
use crate::views::euclidean_polyrhythm_wheel_ui::geometry::WheelLayout;
use crate::views::euclidean_polyrhythm_wheel_ui::theme_adapter::WheelThemeColors;
use crate::views::euclidean_polyrhythm_wheel_ui::{EuclideanWheelProps, MAX_WHEEL_LANES};

pub fn render_lane_strip(
    props: &EuclideanWheelProps,
    colors: &WheelThemeColors,
    layout: &WheelLayout,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let strip = layout.strip_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: strip,
        radii: [10.0; 4],
        fill: WheelThemeColors::draw2d(colors.panel_bg),
        stroke: WheelThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(strip.origin.x + 12.0, strip.origin.y + 10.0, 180.0, 18.0),
        COPY_LBL_LANE_LIST,
        12.0,
        WheelThemeColors::draw2d(colors.text_primary),
    ));

    let lane_count = props.lanes.len().min(MAX_WHEEL_LANES);
    for idx in 0..lane_count {
        let lane = &props.lanes[idx];
        let row = layout.lane_row_rects[idx];
        let selected = idx == props.selected_lane;
        let lane_color = colors.lane_color(idx);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row,
            radii: [5.0; 4],
            fill: WheelThemeColors::draw2d(if selected {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: WheelThemeColors::draw2d(if selected {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if selected { 1.4 } else { 0.8 },
            opacity: if lane.muted { 0.65 } else { 1.0 },
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(row.origin.x + 12.0, row.origin.y + row.size.y * 0.5),
            radius: 4.5,
            fill: WheelThemeColors::draw2d(lane_color),
            stroke: WheelThemeColors::draw2d(colors.card_bg),
            stroke_width: 0.6,
            opacity: if lane.muted { 0.35 } else { 1.0 },
        });
        let flag = if lane.solo {
            " · 独"
        } else if lane.muted {
            " · 静"
        } else {
            ""
        };
        let label = format!(
            "{}  {}/{}  {}  {}{}",
            lane.name,
            lane.pulses,
            lane.steps,
            lane.ratio.label(),
            lane.pitch_label,
            flag
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row.origin.x + 24.0,
                row.origin.y + (row.size.y - 16.0) * 0.5,
                row.size.x - 32.0,
                16.0,
            ),
            label,
            10.5,
            WheelThemeColors::draw2d(if selected {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
    }

    let pcard = layout.param_card_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: pcard,
        radii: [8.0; 4],
        fill: WheelThemeColors::draw2d(colors.card_bg),
        stroke: WheelThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let Some(lane) = props.active_lane() else {
        return;
    };
    let active_color = colors.lane_color(lane.lane_index);
    let step_idx = props.selected_step.min(lane.steps.saturating_sub(1));
    let step_prob = lane.step_probability(step_idx);
    let step_offset = lane.step_offset_ms(step_idx);

    cmds.push(Draw2dCommand::text(
        Rect::new(
            pcard.origin.x + 10.0,
            pcard.origin.y + 8.0,
            pcard.size.x - 20.0,
            18.0,
        ),
        format!(
            "{} · {} · {} {}",
            COPY_LBL_LANE_PARAMS, lane.name, COPY_LBL_PITCH, lane.pitch_label
        ),
        11.5,
        WheelThemeColors::draw2d(colors.text_primary),
    ));

    render_stepper_row(
        COPY_LBL_STEPS,
        &format!("{}", lane.steps),
        layout.steps_dec_rect,
        layout.steps_inc_rect,
        pcard.origin.x + 10.0,
        colors,
        cmds,
    );
    render_stepper_row(
        COPY_LBL_PULSES,
        &format!("{}", lane.pulses),
        layout.pulses_dec_rect,
        layout.pulses_inc_rect,
        pcard.origin.x + 10.0,
        colors,
        cmds,
    );
    render_stepper_row(
        COPY_LBL_ROTATION,
        &format!("{}", lane.rotation),
        layout.rot_dec_rect,
        layout.rot_inc_rect,
        pcard.origin.x + 10.0,
        colors,
        cmds,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(
            pcard.origin.x + 10.0,
            layout.ratio_num_inc_rect.origin.y + 4.0,
            96.0,
            16.0,
        ),
        COPY_LBL_RATIO,
        10.5,
        WheelThemeColors::draw2d(colors.text_secondary),
    ));
    render_pill_button(
        layout.ratio_num_inc_rect,
        &format!("分子 {}", lane.ratio.numerator),
        false,
        colors,
        cmds,
    );
    render_pill_button(
        layout.ratio_den_inc_rect,
        &format!("分母 {}", lane.ratio.denominator),
        false,
        colors,
        cmds,
    );

    let ratch_y = layout.ratchet_btn_rects[0].origin.y + 4.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(pcard.origin.x + 10.0, ratch_y, 72.0, 16.0),
        COPY_LBL_RATCHET,
        10.5,
        WheelThemeColors::draw2d(colors.text_secondary),
    ));
    for (idx, rect) in layout.ratchet_btn_rects.iter().enumerate() {
        let mult = (idx as u8) + 1;
        render_pill_button(
            *rect,
            &format!("{}x", mult),
            lane.ratchet == mult,
            colors,
            cmds,
        );
    }

    render_pill_button(
        layout.mute_btn_rect,
        COPY_BTN_MUTE,
        lane.muted,
        colors,
        cmds,
    );
    render_pill_button(layout.solo_btn_rect, COPY_BTN_SOLO, lane.solo, colors, cmds);

    let meta_y = layout.prob_bar_rect.origin.y - 16.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(pcard.origin.x + 10.0, meta_y, pcard.size.x - 20.0, 15.0),
        format!(
            "{} · {} {} · {} {:+.0}ms · {} {:.0}%",
            COPY_LBL_PROB_CURVE,
            COPY_LBL_STEP_SHORT,
            step_idx + 1,
            COPY_LBL_MICRO_TIMING,
            step_offset,
            COPY_LBL_PROBABILITY,
            step_prob * 100.0
        ),
        9.5,
        WheelThemeColors::draw2d(colors.text_secondary),
    ));

    let bar_area = layout.prob_bar_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar_area,
        radii: [4.0; 4],
        fill: WheelThemeColors::draw2d(colors.meter_track),
        stroke: WheelThemeColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let bar_count = lane.steps.clamp(1, 32);
    let inner_pad = 4.0_f32;
    let total_w = (bar_area.size.x - inner_pad * 2.0).max(16.0);
    let slot_w = total_w / bar_count as f32;
    let bar_w = (slot_w - 2.0).max(2.0);
    let max_h = (bar_area.size.y - 8.0).max(8.0);
    for b in 0..bar_count {
        let src_step = (b * lane.steps) / bar_count;
        let prob = lane.step_probability(src_step);
        let h = (max_h * prob).max(2.0);
        let x = bar_area.origin.x + inner_pad + b as f32 * slot_w + 1.0;
        let y = bar_area.origin.y + bar_area.size.y - 4.0 - h;
        let is_sel = src_step == step_idx;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, y, bar_w, h),
            radii: [1.5; 4],
            fill: WheelThemeColors::draw2d(if is_sel {
                colors.playhead
            } else {
                active_color
            }),
            stroke: WheelThemeColors::draw2d(colors.card_bg),
            stroke_width: 0.0,
            opacity: if lane.muted { 0.3 } else { 0.88 },
        });
    }
}

fn render_stepper_row(
    label: &str,
    value_text: &str,
    dec_rect: Rect,
    inc_rect: Rect,
    label_x: f32,
    colors: &WheelThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::text(
        Rect::new(label_x, dec_rect.origin.y + 4.0, 90.0, 16.0),
        label,
        10.5,
        WheelThemeColors::draw2d(colors.text_secondary),
    ));
    render_pill_button(dec_rect, "-", false, colors, cmds);
    let val_x = dec_rect.origin.x + dec_rect.size.x + 4.0;
    let val_w = (inc_rect.origin.x - val_x - 4.0).max(24.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(val_x, dec_rect.origin.y + 4.0, val_w, 16.0),
        value_text,
        11.0,
        WheelThemeColors::draw2d(colors.text_primary),
    ));
    render_pill_button(inc_rect, "+", false, colors, cmds);
}

fn render_pill_button(
    rect: Rect,
    label: &str,
    active: bool,
    colors: &WheelThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: WheelThemeColors::draw2d(if active {
            colors.accent_primary
        } else {
            colors.panel_bg
        }),
        stroke: WheelThemeColors::draw2d(if active {
            colors.selection_border
        } else {
            colors.border_strong
        }),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 5.0,
            rect.origin.y + 4.0,
            rect.size.x - 8.0,
            16.0,
        ),
        label,
        10.0,
        WheelThemeColors::draw2d(if active {
            colors.text_on_accent
        } else {
            colors.text_primary
        }),
    ));
}
