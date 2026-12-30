use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::epno_pickup_action_canvas_ui::copy::{
    COPY_HARMONIC_LEGEND_EVEN, COPY_HARMONIC_LEGEND_FUND, COPY_HARMONIC_LEGEND_ODD,
    COPY_METER_LEFT, COPY_METER_RIGHT, COPY_METER_SUBTITLE, COPY_TRANSFER_AXIS_IN,
    COPY_TRANSFER_AXIS_OUT, COPY_TRANSFER_PANEL_TITLE, COPY_TRANSFER_SUBTITLE_CURVE,
    COPY_TRANSFER_SUBTITLE_HARMONIC, COPY_TREMOLO_CENTER, COPY_TREMOLO_LEFT, COPY_TREMOLO_RIGHT,
    COPY_TREMOLO_SUBTITLE, COPY_VELOCITY_AXIS_IN, COPY_VELOCITY_AXIS_OUT,
    COPY_VELOCITY_PANEL_TITLE, COPY_VELOCITY_SUBTITLE_CURVE, format_harmonic_order_zh,
    format_peak_db_zh, format_tremolo_rate_depth_zh, format_velocity_curve_zh, model_name_zh,
};
use crate::views::epno_pickup_action_canvas_ui::state::{
    EPNO_HARMONIC_COUNT, EPNO_PICKUP_CURVE_POINTS, EPNO_VELOCITY_CURVE_POINTS,
    EpnoPickupCanvasState,
};
use crate::views::epno_pickup_action_canvas_ui::theme_bridge::EpnoCanvasColors;

pub const EPNO_HARMONIC_PANEL_BUDGET: usize = 360;
pub const EPNO_VELOCITY_PANEL_BUDGET: usize = 290;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicPanelLayout {
    pub panel_rect: Rect,
    pub transfer_plot_rect: Rect,
    pub harmonic_plot_rect: Rect,
}

impl HarmonicPanelLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let pad = 12.0_f32;
        let top_offset = 44.0_f32;
        let bottom_pad = 22.0_f32;
        let gap = 12.0_f32;
        let inner_w = (panel_rect.size.x - pad * 2.0 - gap).max(160.0);
        let inner_h = (panel_rect.size.y - top_offset - bottom_pad).max(80.0);
        let left_w = (inner_w * 0.48).round();
        let right_w = (inner_w - left_w).max(80.0);

        let transfer_plot_rect = Rect::new(
            panel_rect.origin.x + pad,
            panel_rect.origin.y + top_offset,
            left_w,
            inner_h,
        );
        let harmonic_plot_rect = Rect::new(
            transfer_plot_rect.origin.x + left_w + gap,
            panel_rect.origin.y + top_offset,
            right_w,
            inner_h,
        );
        Self {
            panel_rect,
            transfer_plot_rect,
            harmonic_plot_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarmonicPanelStats {
    pub transfer_segments: usize,
    pub harmonic_bars: usize,
    pub total_primitives: usize,
}

pub fn push_harmonic_transfer_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &EpnoPickupCanvasState,
    layout: &HarmonicPanelLayout,
    colors: &EpnoCanvasColors,
) -> HarmonicPanelStats {
    let start_len = cmds.len();
    let pr = layout.panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [8.0; 4],
        fill: EpnoCanvasColors::draw2d(colors.panel_bg),
        stroke: EpnoCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 12.0, pr.origin.y + 8.0, 230.0, 16.0),
        COPY_TRANSFER_PANEL_TITLE,
        12.0,
        EpnoCanvasColors::draw2d(colors.text_primary),
    ));

    let badge_w = 112.0_f32;
    let badge_rect = Rect::new(
        pr.origin.x + pr.size.x - badge_w - 12.0,
        pr.origin.y + 6.0,
        badge_w,
        20.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [5.0; 4],
        fill: EpnoCanvasColors::draw2d(colors.card_bg),
        stroke: EpnoCanvasColors::draw2d(colors.control_border),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 3.0,
            badge_w - 16.0,
            14.0,
        ),
        model_name_zh(state.model),
        9.0,
        EpnoCanvasColors::draw2d(colors.text_primary),
    ));

    let tr = layout.transfer_plot_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(tr.origin.x, tr.origin.y - 16.0, tr.size.x, 14.0),
        COPY_TRANSFER_SUBTITLE_CURVE,
        9.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: tr,
        radii: [6.0; 4],
        fill: EpnoCanvasColors::draw2d(colors.plot_bg),
        stroke: EpnoCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let cx = tr.origin.x + tr.size.x * 0.5;
    let cy = tr.origin.y + tr.size.y * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(tr.origin.x + 4.0, cy),
        end: Vec2::new(tr.origin.x + tr.size.x - 4.0, cy),
        color: EpnoCanvasColors::draw2d_alpha(colors.grid_major, 150),
        width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx, tr.origin.y + 4.0),
        end: Vec2::new(cx, tr.origin.y + tr.size.y - 4.0),
        color: EpnoCanvasColors::draw2d_alpha(colors.grid_major, 150),
        width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(tr.origin.x + 8.0, tr.origin.y + tr.size.y - 8.0),
        end: Vec2::new(tr.origin.x + tr.size.x - 8.0, tr.origin.y + 8.0),
        color: EpnoCanvasColors::draw2d_alpha(colors.transfer_linear, 95),
        width: 1.0,
        opacity: 1.0,
    });

    let curve = state.evaluate_pickup_curve_64();
    let pad_x = 8.0_f32;
    let pad_y = 8.0_f32;
    let usable_w = (tr.size.x - pad_x * 2.0).max(20.0);
    let usable_h = (tr.size.y - pad_y * 2.0).max(20.0);
    let denom = (EPNO_PICKUP_CURVE_POINTS - 1) as f32;

    let mut transfer_segments = 0_usize;
    let mut prev = Vec2::new(
        tr.origin.x + pad_x,
        tr.origin.y + pad_y + (1.0 - (curve[0] + 1.0) * 0.5) * usable_h,
    );
    for (i, &val) in curve.iter().enumerate().skip(1) {
        let u = i as f32 / denom;
        let px = tr.origin.x + pad_x + u * usable_w;
        let py = tr.origin.y + pad_y + (1.0 - (val.clamp(-1.0, 1.0) + 1.0) * 0.5) * usable_h;
        let cur = Vec2::new(px, py);
        cmds.push(Draw2dCommand::Line {
            start: prev,
            end: cur,
            color: EpnoCanvasColors::draw2d(colors.transfer_curve),
            width: 2.0,
            opacity: 1.0,
        });
        prev = cur;
        transfer_segments += 1;
    }

    let op_in = state.telemetry.tine_displacement.clamp(-1.0, 1.0);
    let op_out = state.evaluate_pickup_transfer(op_in);
    let op_pt = Vec2::new(
        tr.origin.x + pad_x + (op_in + 1.0) * 0.5 * usable_w,
        tr.origin.y + pad_y + (1.0 - (op_out + 1.0) * 0.5) * usable_h,
    );
    cmds.push(Draw2dCommand::Circle {
        center: op_pt,
        radius: 6.5,
        fill: EpnoCanvasColors::draw2d_alpha(colors.accent_primary, 75),
        stroke: EpnoCanvasColors::draw2d(colors.accent_primary),
        stroke_width: 1.4,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: op_pt,
        radius: 2.8,
        fill: EpnoCanvasColors::draw2d(colors.accent_primary),
        stroke: EpnoCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(tr.origin.x + 6.0, tr.origin.y + 4.0, 72.0, 13.0),
        COPY_TRANSFER_AXIS_OUT,
        8.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            tr.origin.x + tr.size.x - 60.0,
            tr.origin.y + tr.size.y + 4.0,
            60.0,
            13.0,
        ),
        COPY_TRANSFER_AXIS_IN,
        8.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));

    let hr = layout.harmonic_plot_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(hr.origin.x, hr.origin.y - 16.0, hr.size.x * 0.5, 14.0),
        COPY_TRANSFER_SUBTITLE_HARMONIC,
        9.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));

    let leg_items = [
        (COPY_HARMONIC_LEGEND_FUND, colors.harmonic_fundamental),
        (COPY_HARMONIC_LEGEND_EVEN, colors.harmonic_even),
        (COPY_HARMONIC_LEGEND_ODD, colors.harmonic_odd),
    ];
    let mut lx = hr.origin.x + hr.size.x - 162.0;
    for (lbl, col) in leg_items {
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(lx + 3.0, hr.origin.y - 10.0),
            radius: 3.0,
            fill: EpnoCanvasColors::draw2d(col),
            stroke: EpnoCanvasColors::draw2d_alpha(col, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(lx + 8.0, hr.origin.y - 16.0, 44.0, 13.0),
            lbl,
            8.5,
            EpnoCanvasColors::draw2d(colors.text_secondary),
        ));
        lx += 54.0;
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: hr,
        radii: [6.0; 4],
        fill: EpnoCanvasColors::draw2d(colors.plot_bg),
        stroke: EpnoCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for g in 1..=3 {
        let gy = hr.origin.y + hr.size.y * (g as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(hr.origin.x + 4.0, gy),
            end: Vec2::new(hr.origin.x + hr.size.x - 4.0, gy),
            color: EpnoCanvasColors::draw2d_alpha(colors.grid_minor, 110),
            width: 0.8,
            opacity: 1.0,
        });
    }

    let slot_pad = 10.0_f32;
    let bar_gap = 6.0_f32;
    let inner_bar_w =
        (hr.size.x - slot_pad * 2.0 - bar_gap * (EPNO_HARMONIC_COUNT as f32 - 1.0)).max(24.0);
    let bar_w = inner_bar_w / EPNO_HARMONIC_COUNT as f32;
    let max_bar_h = (hr.size.y - 18.0).max(20.0);

    for (idx, &level) in state.telemetry.harmonic_levels.iter().enumerate() {
        let bx = hr.origin.x + slot_pad + idx as f32 * (bar_w + bar_gap);
        let fill_h = (max_bar_h * level.clamp(0.03, 1.0)).max(4.0);
        let by = hr.origin.y + hr.size.y - 8.0 - fill_h;

        let bar_color = if idx == 0 {
            colors.harmonic_fundamental
        } else if (idx + 1) % 2 == 0 {
            colors.harmonic_even
        } else {
            colors.harmonic_odd
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, hr.origin.y + 8.0, bar_w, max_bar_h),
            radii: [3.0; 4],
            fill: EpnoCanvasColors::draw2d_alpha(colors.card_bg, 110),
            stroke: EpnoCanvasColors::draw2d_alpha(colors.border_subtle, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, by, bar_w, fill_h),
            radii: [3.0; 4],
            fill: EpnoCanvasColors::draw2d(bar_color),
            stroke: EpnoCanvasColors::draw2d_alpha(bar_color, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(bx - 2.0, hr.origin.y + hr.size.y + 4.0, bar_w + 8.0, 13.0),
            format_harmonic_order_zh(idx + 1),
            8.5,
            EpnoCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    HarmonicPanelStats {
        transfer_segments,
        harmonic_bars: EPNO_HARMONIC_COUNT,
        total_primitives: cmds.len().saturating_sub(start_len),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelocityTremoloPanelLayout {
    pub panel_rect: Rect,
    pub velocity_plot_rect: Rect,
    pub tremolo_rect: Rect,
    pub meter_rect: Rect,
}

impl VelocityTremoloPanelLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let pad = 12.0_f32;
        let top_offset = 44.0_f32;
        let bottom_pad = 22.0_f32;
        let gap = 10.0_f32;
        let inner_w = (panel_rect.size.x - pad * 2.0 - gap * 2.0).max(180.0);
        let inner_h = (panel_rect.size.y - top_offset - bottom_pad).max(80.0);

        let vel_w = (inner_w * 0.44).round();
        let meter_w = (inner_w * 0.22).clamp(64.0, 96.0);
        let trem_w = (inner_w - vel_w - meter_w).max(80.0);

        let velocity_plot_rect = Rect::new(
            panel_rect.origin.x + pad,
            panel_rect.origin.y + top_offset,
            vel_w,
            inner_h,
        );
        let tremolo_rect = Rect::new(
            velocity_plot_rect.origin.x + vel_w + gap,
            panel_rect.origin.y + top_offset,
            trem_w,
            inner_h,
        );
        let meter_rect = Rect::new(
            tremolo_rect.origin.x + trem_w + gap,
            panel_rect.origin.y + top_offset,
            meter_w,
            inner_h,
        );

        Self {
            panel_rect,
            velocity_plot_rect,
            tremolo_rect,
            meter_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityTremoloPanelStats {
    pub velocity_segments: usize,
    pub tremolo_arc_segments: usize,
    pub total_primitives: usize,
}

pub fn push_velocity_tremolo_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &EpnoPickupCanvasState,
    layout: &VelocityTremoloPanelLayout,
    colors: &EpnoCanvasColors,
) -> VelocityTremoloPanelStats {
    let start_len = cmds.len();
    let pr = layout.panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [8.0; 4],
        fill: EpnoCanvasColors::draw2d(colors.panel_bg),
        stroke: EpnoCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 12.0, pr.origin.y + 8.0, 210.0, 16.0),
        COPY_VELOCITY_PANEL_TITLE,
        12.0,
        EpnoCanvasColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            pr.origin.x + pr.size.x - 140.0,
            pr.origin.y + 9.0,
            128.0,
            14.0,
        ),
        format_velocity_curve_zh(state.velocity_curve),
        9.0,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));

    let vr = layout.velocity_plot_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(vr.origin.x, vr.origin.y - 16.0, vr.size.x, 14.0),
        COPY_VELOCITY_SUBTITLE_CURVE,
        9.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: vr,
        radii: [6.0; 4],
        fill: EpnoCanvasColors::draw2d(colors.plot_bg),
        stroke: EpnoCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for g in 1..=3 {
        let frac = g as f32 / 4.0;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(vr.origin.x + 4.0, vr.origin.y + vr.size.y * frac),
            end: Vec2::new(
                vr.origin.x + vr.size.x - 4.0,
                vr.origin.y + vr.size.y * frac,
            ),
            color: EpnoCanvasColors::draw2d_alpha(colors.grid_minor, 110),
            width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(vr.origin.x + vr.size.x * frac, vr.origin.y + 4.0),
            end: Vec2::new(
                vr.origin.x + vr.size.x * frac,
                vr.origin.y + vr.size.y - 4.0,
            ),
            color: EpnoCanvasColors::draw2d_alpha(colors.grid_minor, 110),
            width: 0.8,
            opacity: 1.0,
        });
    }
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(vr.origin.x + 8.0, vr.origin.y + vr.size.y - 8.0),
        end: Vec2::new(vr.origin.x + vr.size.x - 8.0, vr.origin.y + 8.0),
        color: EpnoCanvasColors::draw2d_alpha(colors.transfer_linear, 95),
        width: 1.0,
        opacity: 1.0,
    });

    let vel_curve = state.evaluate_velocity_curve_32();
    let pad = 8.0_f32;
    let uw = (vr.size.x - pad * 2.0).max(20.0);
    let uh = (vr.size.y - pad * 2.0).max(20.0);
    let denom = (EPNO_VELOCITY_CURVE_POINTS - 1) as f32;
    let mut velocity_segments = 0_usize;
    let mut prev = Vec2::new(
        vr.origin.x + pad,
        vr.origin.y + pad + (1.0 - vel_curve[0]) * uh,
    );
    for (i, &val) in vel_curve.iter().enumerate().skip(1) {
        let u = i as f32 / denom;
        let cur = Vec2::new(
            vr.origin.x + pad + u * uw,
            vr.origin.y + pad + (1.0 - val.clamp(0.0, 1.0)) * uh,
        );
        cmds.push(Draw2dCommand::Line {
            start: prev,
            end: cur,
            color: EpnoCanvasColors::draw2d(colors.velocity_curve),
            width: 2.1,
            opacity: 1.0,
        });
        prev = cur;
        velocity_segments += 1;
    }

    let sample_idx = ((state.hammer_hardness.clamp(0.0, 1.0) * denom).round() as usize)
        .min(EPNO_VELOCITY_CURVE_POINTS - 1);
    let sample_u = sample_idx as f32 / denom;
    let sample_pt = Vec2::new(
        vr.origin.x + pad + sample_u * uw,
        vr.origin.y + pad + (1.0 - vel_curve[sample_idx]) * uh,
    );
    cmds.push(Draw2dCommand::Circle {
        center: sample_pt,
        radius: 4.5,
        fill: EpnoCanvasColors::draw2d(colors.velocity_curve),
        stroke: EpnoCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(vr.origin.x + 6.0, vr.origin.y + 4.0, 64.0, 13.0),
        COPY_VELOCITY_AXIS_OUT,
        8.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            vr.origin.x + vr.size.x - 56.0,
            vr.origin.y + vr.size.y + 4.0,
            56.0,
            13.0,
        ),
        COPY_VELOCITY_AXIS_IN,
        8.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));

    let tr = layout.tremolo_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(tr.origin.x, tr.origin.y - 16.0, tr.size.x, 14.0),
        COPY_TREMOLO_SUBTITLE,
        9.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: tr,
        radii: [6.0; 4],
        fill: EpnoCanvasColors::draw2d(colors.plot_bg),
        stroke: EpnoCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let radius = (tr.size.x.min(tr.size.y) * 0.36).clamp(24.0, 52.0);
    let center = Vec2::new(
        tr.origin.x + tr.size.x * 0.5,
        tr.origin.y + tr.size.y * 0.64,
    );
    let arc_steps = 16_usize;
    let start_ang = std::f32::consts::PI;
    let end_ang = 0.0_f32;
    let mut prev_arc = Vec2::new(
        center.x + radius * start_ang.cos(),
        center.y - radius * start_ang.sin(),
    );
    for s in 1..=arc_steps {
        let t = s as f32 / arc_steps as f32;
        let ang = start_ang + (end_ang - start_ang) * t;
        let cur = Vec2::new(center.x + radius * ang.cos(), center.y - radius * ang.sin());
        cmds.push(Draw2dCommand::Line {
            start: prev_arc,
            end: cur,
            color: EpnoCanvasColors::draw2d_alpha(colors.grid_major, 175),
            width: 2.2,
            opacity: 1.0,
        });
        prev_arc = cur;
    }

    let swing = state.telemetry.tremolo_phase_rad.sin()
        * state.tremolo_depth.clamp(0.0, 1.0)
        * (0.4 + state.stereo_spread.clamp(0.0, 1.0) * 0.6);
    let needle_ang = std::f32::consts::FRAC_PI_2 - swing * (std::f32::consts::FRAC_PI_2 * 0.85);
    let tip = Vec2::new(
        center.x + (radius - 4.0) * needle_ang.cos(),
        center.y - (radius - 4.0) * needle_ang.sin(),
    );
    cmds.push(Draw2dCommand::Line {
        start: center,
        end: tip,
        color: EpnoCanvasColors::draw2d(colors.tremolo_arc),
        width: 2.6,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: 4.0,
        fill: EpnoCanvasColors::draw2d(colors.tremolo_arc),
        stroke: EpnoCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: tip,
        radius: 3.5,
        fill: EpnoCanvasColors::draw2d(colors.accent_primary),
        stroke: EpnoCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(tr.origin.x + 8.0, center.y - 10.0, 18.0, 13.0),
        COPY_TREMOLO_LEFT,
        8.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(center.x - 8.0, tr.origin.y + 6.0, 18.0, 13.0),
        COPY_TREMOLO_CENTER,
        8.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(tr.origin.x + tr.size.x - 22.0, center.y - 10.0, 18.0, 13.0),
        COPY_TREMOLO_RIGHT,
        8.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            tr.origin.x + 6.0,
            tr.origin.y + tr.size.y - 18.0,
            tr.size.x - 12.0,
            14.0,
        ),
        format_tremolo_rate_depth_zh(state.tremolo_rate_hz, state.tremolo_depth),
        8.5,
        EpnoCanvasColors::draw2d(colors.text_primary),
    ));

    let mr = layout.meter_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(mr.origin.x, mr.origin.y - 16.0, mr.size.x, 14.0),
        COPY_METER_SUBTITLE,
        9.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: mr,
        radii: [6.0; 4],
        fill: EpnoCanvasColors::draw2d(colors.plot_bg),
        stroke: EpnoCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let m_pad = 10.0_f32;
    let m_gap = 8.0_f32;
    let col_w = ((mr.size.x - m_pad * 2.0 - m_gap) * 0.5).max(12.0);
    let track_h = (mr.size.y - 30.0).max(32.0);
    let peaks = [
        (state.telemetry.output_peak_l, COPY_METER_LEFT),
        (state.telemetry.output_peak_r, COPY_METER_RIGHT),
    ];

    for (idx, (peak, label)) in peaks.into_iter().enumerate() {
        let mx = mr.origin.x + m_pad + idx as f32 * (col_w + m_gap);
        let my = mr.origin.y + 8.0;
        let clamped = peak.clamp(0.02, 1.0);
        let fill_h = (track_h * clamped).max(4.0);
        let fill_y = my + track_h - fill_h;
        let fill_col = if clamped > 0.85 {
            colors.meter_peak
        } else {
            colors.meter_fill
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(mx, my, col_w, track_h),
            radii: [3.0; 4],
            fill: EpnoCanvasColors::draw2d(colors.card_bg),
            stroke: EpnoCanvasColors::draw2d_alpha(colors.border_subtle, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(mx, fill_y, col_w, fill_h),
            radii: [3.0; 4],
            fill: EpnoCanvasColors::draw2d(fill_col),
            stroke: EpnoCanvasColors::draw2d_alpha(fill_col, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(mx, fill_y),
            end: Vec2::new(mx + col_w, fill_y),
            color: EpnoCanvasColors::draw2d(colors.text_primary),
            width: 1.4,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(mx - 2.0, my + track_h + 4.0, col_w + 16.0, 13.0),
            if idx == 0 { "左" } else { "右" },
            8.5,
            EpnoCanvasColors::draw2d(colors.text_secondary),
        ));
        let _ = label;
    }

    let peak_max = state
        .telemetry
        .output_peak_l
        .max(state.telemetry.output_peak_r);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            mr.origin.x,
            mr.origin.y + mr.size.y + 4.0,
            mr.size.x + 8.0,
            13.0,
        ),
        format_peak_db_zh(peak_max),
        8.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));

    VelocityTremoloPanelStats {
        velocity_segments,
        tremolo_arc_segments: arc_steps,
        total_primitives: cmds.len().saturating_sub(start_len),
    }
}
