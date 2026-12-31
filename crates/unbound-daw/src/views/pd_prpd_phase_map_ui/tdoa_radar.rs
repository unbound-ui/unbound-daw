use crate::views::studio_theme::StudioThemeTokens;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_AXIS_DEPTH, COPY_PANEL_LOCALIZATION, COPY_PANEL_RADAR, COPY_RADAR_PLANE_LABEL,
    COPY_RADAR_RING_LABEL, COPY_ROW_CONFIDENCE, COPY_ROW_COORDS, COPY_ROW_FREQ, COPY_ROW_RMSE,
    COPY_SENSOR_PREFIX, COPY_SOURCE_LABEL, COPY_UNIT_HZ, COPY_UNIT_METER, format_confidence_zh,
    format_coords_zh, format_rmse_zh,
};
use super::state::PdPrpdViewState;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TdoaRadarLayout {
    pub radar_card_rect: Rect,
    pub radar_center: Vec2,
    pub radar_radius: f32,
    pub info_card_rect: Rect,
}

impl TdoaRadarLayout {
    #[must_use]
    pub fn compute(area_rect: Rect) -> Self {
        let gap = 12.0_f32;
        let info_h = 186.0_f32.min(area_rect.size.y * 0.40);
        let radar_h = (area_rect.size.y - info_h - gap).max(160.0);
        let radar_card_rect = Rect::new(
            area_rect.origin.x,
            area_rect.origin.y,
            area_rect.size.x,
            radar_h,
        );
        let info_card_rect = Rect::new(
            area_rect.origin.x,
            area_rect.origin.y + radar_h + gap,
            area_rect.size.x,
            info_h,
        );
        let inner_h = (radar_h - 68.0).max(80.0);
        let inner_w = (area_rect.size.x - 44.0).max(80.0);
        let radar_radius = inner_w.min(inner_h) * 0.45;
        let radar_center = Vec2::new(
            radar_card_rect.origin.x + radar_card_rect.size.x * 0.5,
            radar_card_rect.origin.y + 40.0 + inner_h * 0.5,
        );
        Self {
            radar_card_rect,
            radar_center,
            radar_radius,
            info_card_rect,
        }
    }
}

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

pub fn push_tdoa_radar_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PdPrpdViewState,
    layout: &TdoaRadarLayout,
    tokens: &StudioThemeTokens,
) -> usize {
    let start = cmds.len();
    let rr = layout.radar_card_rect;
    let ir = layout.info_card_rect;
    let center = layout.radar_center;
    let radius = layout.radar_radius;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: rr,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rr.origin.x + 14.0, rr.origin.y + 12.0, 240.0, 20.0),
        COPY_PANEL_RADAR,
        13.5,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rr.origin.x + rr.size.x - 108.0,
            rr.origin.y + 14.0,
            96.0,
            14.0,
        ),
        COPY_RADAR_PLANE_LABEL,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::Circle {
        center,
        radius,
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.strong.to_draw2d(),
        stroke_width: 1.1,
        opacity: 1.0,
    });
    for ring_idx in 1..=2_usize {
        let frac = ring_idx as f32 / 3.0;
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: radius * frac,
            fill: none_color(),
            stroke: tokens.timeline.grid_beat.with_alpha(130).to_draw2d(),
            stroke_width: 0.8,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center.x - radius, center.y),
        end: Vec2::new(center.x + radius, center.y),
        color: tokens.timeline.grid_bar.with_alpha(120).to_draw2d(),
        width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center.x, center.y - radius),
        end: Vec2::new(center.x, center.y + radius),
        color: tokens.timeline.grid_bar.with_alpha(120).to_draw2d(),
        width: 0.8,
        opacity: 1.0,
    });

    let mut min_x = state.source_pos_m[0];
    let mut max_x = state.source_pos_m[0];
    let mut min_y = state.source_pos_m[1];
    let mut max_y = state.source_pos_m[1];
    let mut min_z = state.source_pos_m[2];
    let mut max_z = state.source_pos_m[2];
    for s in &state.sensor_positions_m {
        if s[0] < min_x {
            min_x = s[0];
        }
        if s[0] > max_x {
            max_x = s[0];
        }
        if s[1] < min_y {
            min_y = s[1];
        }
        if s[1] > max_y {
            max_y = s[1];
        }
        if s[2] < min_z {
            min_z = s[2];
        }
        if s[2] > max_z {
            max_z = s[2];
        }
    }

    let mid_x = (min_x + max_x) * 0.5;
    let mid_y = (min_y + max_y) * 0.5;
    let span = (max_x - min_x).max(max_y - min_y).max(1.0) * 1.25;
    let scale = (radius * 1.65) / span;

    let project = |p: [f32; 3]| -> Vec2 {
        let px = center.x + (p[0] - mid_x) * scale;
        let py = center.y - (p[1] - mid_y) * scale;
        let dx = px - center.x;
        let dy = py - center.y;
        let dist = (dx * dx + dy * dy).sqrt();
        let max_r = radius - 10.0;
        if dist > max_r && dist > 1e-4 {
            Vec2::new(center.x + dx * max_r / dist, center.y + dy * max_r / dist)
        } else {
            Vec2::new(px, py)
        }
    };

    let src_pt = project(state.source_pos_m);

    for sensor in &state.sensor_positions_m {
        let sp = project(*sensor);
        cmds.push(Draw2dCommand::Line {
            start: sp,
            end: src_pt,
            color: tokens.accent.selection_border.with_alpha(150).to_draw2d(),
            width: 1.0,
            opacity: 1.0,
        });
    }

    for (idx, sensor) in state.sensor_positions_m.iter().enumerate() {
        let sp = project(*sensor);
        cmds.push(Draw2dCommand::Circle {
            center: sp,
            radius: 7.0,
            fill: tokens.accent.primary.to_draw2d(),
            stroke: tokens.border.focus_ring.to_draw2d(),
            stroke_width: 1.2,
            opacity: 1.0,
        });
        let label = format!("{COPY_SENSOR_PREFIX}{}", idx + 1);
        let lx = if sp.x >= center.x {
            sp.x + 9.0
        } else {
            sp.x - 31.0
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(lx, sp.y - 7.0, 28.0, 14.0),
            &label,
            9.5,
            tokens.text.primary.to_draw2d(),
        ));
    }

    let halo_r = (state.residual_rmse_m * scale * 4.0).clamp(14.0, radius * 0.34);
    cmds.push(Draw2dCommand::Circle {
        center: src_pt,
        radius: halo_r,
        fill: tokens.status.error.with_alpha(55).to_draw2d(),
        stroke: tokens.status.error.with_alpha(185).to_draw2d(),
        stroke_width: 1.1,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: src_pt,
        radius: 6.5,
        fill: tokens.status.error.to_draw2d(),
        stroke: tokens.text.on_accent.to_draw2d(),
        stroke_width: 1.4,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(src_pt.x + 10.0, src_pt.y - 8.0, 52.0, 14.0),
        COPY_SOURCE_LABEL,
        10.0,
        tokens.status.error.to_draw2d(),
    ));

    let ring_info = format!(
        "{COPY_RADAR_RING_LABEL} {:.1} {COPY_UNIT_METER}",
        span * 0.5
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rr.origin.x + 14.0,
            rr.origin.y + rr.size.y - 22.0,
            rr.size.x - 28.0,
            14.0,
        ),
        &ring_info,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: ir,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(ir.origin.x + 14.0, ir.origin.y + 12.0, 220.0, 20.0),
        COPY_PANEL_LOCALIZATION,
        13.0,
        tokens.text.primary.to_draw2d(),
    ));

    let coords_text = format_coords_zh(state.source_pos_m);
    let rmse_text = format_rmse_zh(state.residual_rmse_m);
    let freq_text = format!("{} {COPY_UNIT_HZ}", state.grid_freq_hz);
    let conf_text = format_confidence_zh(state.confidence_pct);

    let row_x = ir.origin.x + 14.0;
    let val_x = ir.origin.x + 116.0;
    let bar_w = (ir.size.x - 170.0).max(120.0);

    push_info_row(
        cmds,
        row_x,
        val_x,
        ir.origin.y + 42.0,
        COPY_ROW_COORDS,
        &coords_text,
        tokens,
    );
    push_info_row(
        cmds,
        row_x,
        val_x,
        ir.origin.y + 66.0,
        COPY_ROW_RMSE,
        &rmse_text,
        tokens,
    );
    push_info_row(
        cmds,
        row_x,
        val_x,
        ir.origin.y + 90.0,
        COPY_ROW_FREQ,
        &freq_text,
        tokens,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(row_x, ir.origin.y + 114.0, 96.0, 14.0),
        COPY_ROW_CONFIDENCE,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    let meter_rect = Rect::new(val_x, ir.origin.y + 116.0, bar_w, 10.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: meter_rect,
        radii: [5.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 0.7,
        opacity: 1.0,
    });
    let conf_frac = (state.confidence_pct / 100.0).clamp(0.0, 1.0);
    let conf_color = if state.confidence_pct >= 85.0 {
        tokens.status.success
    } else if state.confidence_pct >= 65.0 {
        tokens.status.warning
    } else {
        tokens.status.error
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            meter_rect.origin.x,
            meter_rect.origin.y,
            (meter_rect.size.x * conf_frac).max(4.0),
            meter_rect.size.y,
        ),
        radii: [5.0; 4],
        fill: conf_color.to_draw2d(),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            meter_rect.origin.x + meter_rect.size.x + 8.0,
            ir.origin.y + 114.0,
            48.0,
            14.0,
        ),
        &conf_text,
        10.0,
        tokens.text.primary.to_draw2d(),
    ));

    let z_y = ir.origin.y + 148.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(row_x, z_y, 96.0, 14.0),
        COPY_AXIS_DEPTH,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    let z_track = Rect::new(val_x, z_y + 3.0, (ir.size.x - 134.0).max(120.0), 8.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: z_track,
        radii: [4.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 0.7,
        opacity: 1.0,
    });
    let z_span = (max_z - min_z).max(0.5);
    for sensor in &state.sensor_positions_m {
        let zf = ((sensor[2] - min_z) / z_span).clamp(0.0, 1.0);
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(
                z_track.origin.x + z_track.size.x * zf,
                z_track.origin.y + 4.0,
            ),
            radius: 3.5,
            fill: tokens.accent.primary.to_draw2d(),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
    let szf = ((state.source_pos_m[2] - min_z) / z_span).clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            z_track.origin.x + z_track.size.x * szf,
            z_track.origin.y + 4.0,
        ),
        radius: 5.0,
        fill: tokens.status.error.to_draw2d(),
        stroke: tokens.text.on_accent.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.len().saturating_sub(start)
}

fn push_info_row(
    cmds: &mut Vec<Draw2dCommand>,
    label_x: f32,
    value_x: f32,
    y: f32,
    label: &str,
    value: &str,
    tokens: &StudioThemeTokens,
) {
    cmds.push(Draw2dCommand::text(
        Rect::new(label_x, y, 96.0, 14.0),
        label,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(value_x, y, 240.0, 14.0),
        value,
        10.5,
        tokens.text.primary.to_draw2d(),
    ));
}
