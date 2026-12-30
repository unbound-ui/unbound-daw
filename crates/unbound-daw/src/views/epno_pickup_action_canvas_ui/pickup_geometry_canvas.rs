use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::epno_pickup_action_canvas_ui::copy::{
    COPY_PICKUP_LEGEND_CROSSHAIR, COPY_PICKUP_LEGEND_FLUX, COPY_PICKUP_LEGEND_VIBRATION,
    COPY_PICKUP_PANEL_TITLE, COPY_READOUT_ACTIVE_VOICES, COPY_READOUT_BARK_INTENSITY,
    COPY_READOUT_HORIZONTAL_OFFSET, COPY_READOUT_VERTICAL_DISTANCE, format_bark_percent_zh,
    format_offset_zh, format_vertical_distance_zh, format_voices_zh, model_structure_caption_zh,
};
use crate::views::epno_pickup_action_canvas_ui::state::{
    EPNO_MAX_HORIZONTAL_OFFSET, EPNO_MAX_VERTICAL_DISTANCE, EPNO_MIN_HORIZONTAL_OFFSET,
    EPNO_MIN_VERTICAL_DISTANCE, EpnoCanvasIntent, EpnoCanvasModelKind, EpnoPickupCanvasState,
};
use crate::views::epno_pickup_action_canvas_ui::theme_bridge::EpnoCanvasColors;

pub const EPNO_PICKUP_PANEL_BUDGET: usize = 650;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickupGeometryLayout {
    pub panel_rect: Rect,
    pub chamber_rect: Rect,
    pub drag_zone_rect: Rect,
    pub readout_col_rect: Rect,
}

impl PickupGeometryLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let pad = 12.0_f32;
        let header_h = 28.0_f32;
        let col_w = (panel_rect.size.x * 0.22).clamp(186.0, 236.0);
        let gap = 10.0_f32;

        let inner_y = panel_rect.origin.y + header_h + 6.0;
        let inner_h = (panel_rect.size.y - header_h - pad - 6.0).max(120.0);

        let chamber_w = (panel_rect.size.x - pad * 2.0 - col_w - gap).max(260.0);
        let chamber_rect = Rect::new(panel_rect.origin.x + pad, inner_y, chamber_w, inner_h);

        let drag_w = (chamber_w * 0.34).clamp(120.0, 260.0);
        let drag_h = (inner_h - 32.0).max(80.0);
        let drag_zone_rect = Rect::new(
            chamber_rect.origin.x + chamber_w - drag_w - 18.0,
            chamber_rect.origin.y + 16.0,
            drag_w,
            drag_h,
        );

        let readout_col_rect = Rect::new(
            chamber_rect.origin.x + chamber_w + gap,
            inner_y,
            col_w,
            inner_h,
        );

        Self {
            panel_rect,
            chamber_rect,
            drag_zone_rect,
            readout_col_rect,
        }
    }

    #[must_use]
    pub fn crosshair_position(&self, horizontal_offset: f32, vertical_distance: f32) -> Vec2 {
        let u = ((vertical_distance - EPNO_MIN_VERTICAL_DISTANCE)
            / (EPNO_MAX_VERTICAL_DISTANCE - EPNO_MIN_VERTICAL_DISTANCE))
            .clamp(0.0, 1.0);
        let v = ((horizontal_offset - EPNO_MIN_HORIZONTAL_OFFSET)
            / (EPNO_MAX_HORIZONTAL_OFFSET - EPNO_MIN_HORIZONTAL_OFFSET))
            .clamp(0.0, 1.0);
        let x = self.drag_zone_rect.origin.x + 16.0 + u * (self.drag_zone_rect.size.x - 32.0);
        let y =
            self.drag_zone_rect.origin.y + 16.0 + (1.0 - v) * (self.drag_zone_rect.size.y - 32.0);
        Vec2::new(x, y)
    }

    #[must_use]
    pub fn coords_to_pickup_params(&self, x: f32, y: f32) -> (f32, f32) {
        let inner_w = (self.drag_zone_rect.size.x - 32.0).max(1.0);
        let inner_h = (self.drag_zone_rect.size.y - 32.0).max(1.0);
        let u = ((x - (self.drag_zone_rect.origin.x + 16.0)) / inner_w).clamp(0.0, 1.0);
        let v = 1.0 - ((y - (self.drag_zone_rect.origin.y + 16.0)) / inner_h).clamp(0.0, 1.0);

        let vertical_distance = EPNO_MIN_VERTICAL_DISTANCE
            + u * (EPNO_MAX_VERTICAL_DISTANCE - EPNO_MIN_VERTICAL_DISTANCE);
        let horizontal_offset = EPNO_MIN_HORIZONTAL_OFFSET
            + v * (EPNO_MAX_HORIZONTAL_OFFSET - EPNO_MIN_HORIZONTAL_OFFSET);
        (
            horizontal_offset.clamp(EPNO_MIN_HORIZONTAL_OFFSET, EPNO_MAX_HORIZONTAL_OFFSET),
            vertical_distance.clamp(EPNO_MIN_VERTICAL_DISTANCE, EPNO_MAX_VERTICAL_DISTANCE),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickupGeometryStats {
    pub grid_primitives: usize,
    pub mechanism_primitives: usize,
    pub flux_segments: usize,
    pub total_primitives: usize,
}

#[must_use]
pub fn hit_test_pickup_geometry_panel(
    _state: &EpnoPickupCanvasState,
    layout: &PickupGeometryLayout,
    x: f32,
    y: f32,
) -> Option<EpnoCanvasIntent> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let z = layout.drag_zone_rect;
    let margin = 12.0_f32;
    if x >= z.origin.x - margin
        && x <= z.origin.x + z.size.x + margin
        && y >= z.origin.y - margin
        && y <= z.origin.y + z.size.y + margin
    {
        let (horizontal_offset, vertical_distance) = layout.coords_to_pickup_params(x, y);
        return Some(EpnoCanvasIntent::DragPickupCrosshair {
            horizontal_offset,
            vertical_distance,
        });
    }
    None
}

pub fn push_pickup_geometry_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &EpnoPickupCanvasState,
    layout: &PickupGeometryLayout,
    colors: &EpnoCanvasColors,
) -> PickupGeometryStats {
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
        COPY_PICKUP_PANEL_TITLE,
        12.0,
        EpnoCanvasColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 242.0, pr.origin.y + 9.0, 210.0, 14.0),
        model_structure_caption_zh(state.model),
        9.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));

    push_legend_row(cmds, pr, colors);

    let cr = layout.chamber_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: cr,
        radii: [6.0; 4],
        fill: EpnoCanvasColors::draw2d(colors.plot_bg),
        stroke: EpnoCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let grid_start = cmds.len();
    for i in 1..=6 {
        let frac = i as f32 / 7.0;
        let gx = cr.origin.x + cr.size.x * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, cr.origin.y + 4.0),
            end: Vec2::new(gx, cr.origin.y + cr.size.y - 4.0),
            color: EpnoCanvasColors::draw2d_alpha(colors.grid_minor, 110),
            width: 0.8,
            opacity: 1.0,
        });
    }
    for j in 1..=3 {
        let frac = j as f32 / 4.0;
        let gy = cr.origin.y + cr.size.y * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cr.origin.x + 4.0, gy),
            end: Vec2::new(cr.origin.x + cr.size.x - 4.0, gy),
            color: EpnoCanvasColors::draw2d_alpha(colors.grid_minor, 110),
            width: 0.8,
            opacity: 1.0,
        });
    }
    let mid_y = cr.origin.y + cr.size.y * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cr.origin.x + 6.0, mid_y),
        end: Vec2::new(cr.origin.x + cr.size.x - 6.0, mid_y),
        color: EpnoCanvasColors::draw2d_alpha(colors.grid_major, 160),
        width: 1.0,
        opacity: 1.0,
    });
    let grid_primitives = cmds.len().saturating_sub(grid_start);

    let mech_start = cmds.len();
    let crosshair = layout.crosshair_position(state.horizontal_offset, state.vertical_distance);
    let tip_pos = push_model_assembly(cmds, state, layout, colors);
    let mechanism_primitives = cmds.len().saturating_sub(mech_start);

    let flux_segments = push_magnetic_flux_arcs(cmds, state, tip_pos, crosshair, cr, colors);

    push_pickup_crosshair(cmds, layout, crosshair, colors);
    push_readout_cards(cmds, state, layout.readout_col_rect, colors);

    let total_primitives = cmds.len().saturating_sub(start_len);
    PickupGeometryStats {
        grid_primitives,
        mechanism_primitives,
        flux_segments,
        total_primitives,
    }
}

fn push_legend_row(cmds: &mut Vec<Draw2dCommand>, pr: Rect, colors: &EpnoCanvasColors) {
    let items = [
        (COPY_PICKUP_LEGEND_VIBRATION, colors.tine_metal),
        (COPY_PICKUP_LEGEND_FLUX, colors.magnetic_flux),
        (COPY_PICKUP_LEGEND_CROSSHAIR, colors.pickup_pole),
    ];
    let mut x = pr.origin.x + pr.size.x - 320.0;
    let y = pr.origin.y + 10.0;
    for (label, color) in items {
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(x + 4.0, y + 6.0),
            radius: 3.5,
            fill: EpnoCanvasColors::draw2d(color),
            stroke: EpnoCanvasColors::draw2d_alpha(color, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 12.0, y, 88.0, 14.0),
            label,
            9.0,
            EpnoCanvasColors::draw2d(colors.text_secondary),
        ));
        x += 104.0;
    }
}

fn push_model_assembly(
    cmds: &mut Vec<Draw2dCommand>,
    state: &EpnoPickupCanvasState,
    layout: &PickupGeometryLayout,
    colors: &EpnoCanvasColors,
) -> Vec2 {
    let cr = layout.chamber_rect;
    let anchor_x = cr.origin.x + 28.0;
    let anchor_y = cr.origin.y + cr.size.y * 0.56;
    let tip_x = (layout.drag_zone_rect.origin.x - 16.0).max(anchor_x + 140.0);
    let max_deflection = (cr.size.y * 0.16).clamp(14.0, 32.0);
    let disp_y = -state.telemetry.tine_displacement * max_deflection;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(anchor_x - 14.0, anchor_y - 26.0, 22.0, 52.0),
        radii: [4.0; 4],
        fill: EpnoCanvasColors::draw2d(colors.card_bg),
        stroke: EpnoCanvasColors::draw2d(colors.border_strong),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    match state.model {
        EpnoCanvasModelKind::Stage1973Tine => {
            let tonebar_y = anchor_y - 34.0;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(anchor_x + 8.0, anchor_y - 16.0),
                end: Vec2::new(anchor_x + 48.0, tonebar_y),
                color: EpnoCanvasColors::draw2d(colors.tonebar_arm),
                width: 4.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(anchor_x + 48.0, tonebar_y),
                end: Vec2::new(tip_x - 24.0, tonebar_y + 4.0),
                color: EpnoCanvasColors::draw2d(colors.tonebar_arm),
                width: 5.5,
                opacity: 1.0,
            });
            push_hammer_felt(
                cmds,
                anchor_x + 62.0,
                anchor_y + 34.0,
                state.hammer_hardness,
                colors,
            );
        }
        EpnoCanvasModelKind::MarkI1978Bark => {
            let tonebar_y = anchor_y - 40.0;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(anchor_x + 8.0, anchor_y - 18.0),
                end: Vec2::new(anchor_x + 36.0, tonebar_y),
                color: EpnoCanvasColors::draw2d(colors.tonebar_arm),
                width: 4.5,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(anchor_x + 36.0, tonebar_y),
                end: Vec2::new(tip_x - 10.0, tonebar_y - 6.0),
                color: EpnoCanvasColors::draw2d(colors.tonebar_arm),
                width: 6.5,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(tip_x - 36.0, tonebar_y - 13.0, 26.0, 10.0),
                radii: [3.0; 4],
                fill: EpnoCanvasColors::draw2d(colors.status_warning),
                stroke: EpnoCanvasColors::draw2d(colors.border_strong),
                stroke_width: 1.0,
                opacity: 0.9,
            });
            push_hammer_felt(
                cmds,
                anchor_x + 76.0,
                anchor_y + 32.0,
                state.hammer_hardness,
                colors,
            );
        }
        EpnoCanvasModelKind::Reed200AClassic => {
            let comb_x = tip_x - 74.0;
            let comb_w = 82.0_f32;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(comb_x, anchor_y - 44.0, comb_w, 12.0),
                radii: [2.0; 4],
                fill: EpnoCanvasColors::draw2d(colors.card_bg),
                stroke: EpnoCanvasColors::draw2d(colors.accent_primary),
                stroke_width: 1.1,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(comb_x, anchor_y + 32.0, comb_w, 12.0),
                radii: [2.0; 4],
                fill: EpnoCanvasColors::draw2d(colors.card_bg),
                stroke: EpnoCanvasColors::draw2d(colors.accent_primary),
                stroke_width: 1.1,
                opacity: 1.0,
            });
            for k in 0..5 {
                let tx = comb_x + 10.0 + k as f32 * 15.0;
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(tx, anchor_y - 32.0),
                    end: Vec2::new(tx, anchor_y - 18.0),
                    color: EpnoCanvasColors::draw2d(colors.accent_primary),
                    width: 2.0,
                    opacity: 1.0,
                });
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(tx, anchor_y + 32.0),
                    end: Vec2::new(tx, anchor_y + 18.0),
                    color: EpnoCanvasColors::draw2d(colors.accent_primary),
                    width: 2.0,
                    opacity: 1.0,
                });
            }
            push_hammer_felt(
                cmds,
                anchor_x + 54.0,
                anchor_y + 36.0,
                state.hammer_hardness,
                colors,
            );
        }
        EpnoCanvasModelKind::ClavinetD6Funk => {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(tip_x - 8.0, anchor_y - 22.0, 14.0, 44.0),
                radii: [3.0; 4],
                fill: EpnoCanvasColors::draw2d(colors.card_bg),
                stroke: EpnoCanvasColors::draw2d(colors.border_strong),
                stroke_width: 1.1,
                opacity: 1.0,
            });
            let mid_x = (anchor_x + tip_x) * 0.5;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(mid_x - 42.0, anchor_y - 38.0, 84.0, 11.0),
                radii: [3.0; 4],
                fill: EpnoCanvasColors::draw2d(colors.selection_fill),
                stroke: EpnoCanvasColors::draw2d(colors.pickup_pole),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(mid_x - 42.0, anchor_y + 27.0, 84.0, 11.0),
                radii: [3.0; 4],
                fill: EpnoCanvasColors::draw2d(colors.selection_fill),
                stroke: EpnoCanvasColors::draw2d(colors.pickup_pole),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(anchor_x + 56.0, anchor_y + 10.0, 22.0, 14.0),
                radii: [3.0; 4],
                fill: EpnoCanvasColors::draw2d(colors.status_warning),
                stroke: EpnoCanvasColors::draw2d(colors.border_strong),
                stroke_width: 1.0,
                opacity: 1.0,
            });
        }
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(anchor_x + 8.0, anchor_y),
        end: Vec2::new(tip_x, anchor_y),
        color: EpnoCanvasColors::draw2d_alpha(colors.text_disabled, 130),
        width: 1.0,
        opacity: 1.0,
    });

    let segments = 16_usize;
    let span = tip_x - (anchor_x + 8.0);
    let mut prev = Vec2::new(anchor_x + 8.0, anchor_y);
    let mut prev_ghost_hi = prev;
    let mut prev_ghost_lo = prev;

    for s in 1..=segments {
        let t = s as f32 / segments as f32;
        let shape = match state.model {
            EpnoCanvasModelKind::ClavinetD6Funk => (t * std::f32::consts::PI).sin(),
            _ => t * t,
        };
        let x = anchor_x + 8.0 + span * t;
        let y =
            (anchor_y + disp_y * shape).clamp(cr.origin.y + 10.0, cr.origin.y + cr.size.y - 10.0);
        let cur = Vec2::new(x, y);

        let ghost_amp = (max_deflection * (0.35 + state.telemetry.bark_intensity * 0.55)) * shape;
        let cur_hi = Vec2::new(
            x,
            (anchor_y - ghost_amp).clamp(cr.origin.y + 10.0, cr.origin.y + cr.size.y - 10.0),
        );
        let cur_lo = Vec2::new(
            x,
            (anchor_y + ghost_amp).clamp(cr.origin.y + 10.0, cr.origin.y + cr.size.y - 10.0),
        );

        cmds.push(Draw2dCommand::Line {
            start: prev_ghost_hi,
            end: cur_hi,
            color: EpnoCanvasColors::draw2d_alpha(colors.tine_metal, 70),
            width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: prev_ghost_lo,
            end: cur_lo,
            color: EpnoCanvasColors::draw2d_alpha(colors.tine_metal, 70),
            width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: prev,
            end: cur,
            color: EpnoCanvasColors::draw2d(colors.tine_metal),
            width: 2.8,
            opacity: 1.0,
        });

        prev = cur;
        prev_ghost_hi = cur_hi;
        prev_ghost_lo = cur_lo;
    }

    let tip_y = match state.model {
        EpnoCanvasModelKind::ClavinetD6Funk => {
            (anchor_y + disp_y).clamp(cr.origin.y + 14.0, cr.origin.y + cr.size.y - 14.0)
        }
        _ => prev.y,
    };
    let tip_center = Vec2::new(tip_x, tip_y);

    cmds.push(Draw2dCommand::Circle {
        center: tip_center,
        radius: 6.0,
        fill: EpnoCanvasColors::draw2d_alpha(colors.tine_metal, 90),
        stroke: EpnoCanvasColors::draw2d(colors.tine_metal),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    tip_center
}

fn push_hammer_felt(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    hardness: f32,
    colors: &EpnoCanvasColors,
) {
    let lift = hardness.clamp(0.0, 1.0) * 10.0;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(x - 24.0, y + 12.0),
        end: Vec2::new(x, y - lift),
        color: EpnoCanvasColors::draw2d(colors.tonebar_arm),
        width: 2.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x - 8.0, y - lift - 10.0, 16.0, 12.0),
        radii: [4.0; 4],
        fill: EpnoCanvasColors::draw2d(colors.status_warning),
        stroke: EpnoCanvasColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
}

fn push_magnetic_flux_arcs(
    cmds: &mut Vec<Draw2dCommand>,
    state: &EpnoPickupCanvasState,
    tip: Vec2,
    crosshair: Vec2,
    chamber: Rect,
    colors: &EpnoCanvasColors,
) -> usize {
    let start_len = cmds.len();
    let arc_count = 5_usize;
    let steps = 8_usize;
    let alpha_base = (85.0 + state.telemetry.bark_intensity * 130.0).clamp(70.0, 220.0) as u8;

    for a in 0..arc_count {
        let spread = (a as f32 - 2.0) * 16.0 * (0.55 + state.telemetry.bark_intensity * 0.55);
        let ctrl_x = (tip.x + crosshair.x) * 0.5;
        let ctrl_y = ((tip.y + crosshair.y) * 0.5 + spread).clamp(
            chamber.origin.y + 10.0,
            chamber.origin.y + chamber.size.y - 10.0,
        );
        let mut prev = tip;
        for s in 1..=steps {
            let t = s as f32 / steps as f32;
            let inv = 1.0 - t;
            let px = inv * inv * tip.x + 2.0 * inv * t * ctrl_x + t * t * crosshair.x;
            let py = (inv * inv * tip.y + 2.0 * inv * t * ctrl_y + t * t * crosshair.y).clamp(
                chamber.origin.y + 8.0,
                chamber.origin.y + chamber.size.y - 8.0,
            );
            let cur = Vec2::new(px, py);
            cmds.push(Draw2dCommand::Line {
                start: prev,
                end: cur,
                color: EpnoCanvasColors::draw2d_alpha(colors.magnetic_flux, alpha_base),
                width: if a == 2 { 1.6 } else { 1.1 },
                opacity: 1.0,
            });
            prev = cur;
        }
    }

    cmds.len().saturating_sub(start_len)
}

fn push_pickup_crosshair(
    cmds: &mut Vec<Draw2dCommand>,
    layout: &PickupGeometryLayout,
    crosshair: Vec2,
    colors: &EpnoCanvasColors,
) {
    let z = layout.drag_zone_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: z,
        radii: [6.0; 4],
        fill: EpnoCanvasColors::draw2d_alpha(colors.selection_fill, 40),
        stroke: EpnoCanvasColors::draw2d_alpha(colors.selection_border, 150),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(crosshair.x, z.origin.y + 4.0),
        end: Vec2::new(crosshair.x, z.origin.y + z.size.y - 4.0),
        color: EpnoCanvasColors::draw2d_alpha(colors.pickup_pole, 175),
        width: 1.1,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(z.origin.x + 4.0, crosshair.y),
        end: Vec2::new(z.origin.x + z.size.x - 4.0, crosshair.y),
        color: EpnoCanvasColors::draw2d_alpha(colors.pickup_pole, 175),
        width: 1.1,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Circle {
        center: crosshair,
        radius: 12.0,
        fill: EpnoCanvasColors::draw2d_alpha(colors.pickup_pole, 55),
        stroke: EpnoCanvasColors::draw2d(colors.pickup_pole),
        stroke_width: 1.6,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: crosshair,
        radius: 4.5,
        fill: EpnoCanvasColors::draw2d(colors.pickup_pole),
        stroke: EpnoCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 1.0,
        opacity: 1.0,
    });
}

fn push_readout_cards(
    cmds: &mut Vec<Draw2dCommand>,
    state: &EpnoPickupCanvasState,
    col: Rect,
    colors: &EpnoCanvasColors,
) {
    let gap = 8.0_f32;
    let card_h = ((col.size.y - gap * 3.0) / 4.0).max(32.0);
    let entries = [
        (
            COPY_READOUT_HORIZONTAL_OFFSET,
            format_offset_zh(state.horizontal_offset),
            (state.horizontal_offset + 1.0) * 0.5,
            colors.pickup_pole,
        ),
        (
            COPY_READOUT_VERTICAL_DISTANCE,
            format_vertical_distance_zh(state.vertical_distance),
            ((state.vertical_distance - EPNO_MIN_VERTICAL_DISTANCE)
                / (EPNO_MAX_VERTICAL_DISTANCE - EPNO_MIN_VERTICAL_DISTANCE))
                .clamp(0.0, 1.0),
            colors.magnetic_flux,
        ),
        (
            COPY_READOUT_BARK_INTENSITY,
            format_bark_percent_zh(state.telemetry.bark_intensity),
            state.telemetry.bark_intensity.clamp(0.0, 1.0),
            colors.status_warning,
        ),
        (
            COPY_READOUT_ACTIVE_VOICES,
            format_voices_zh(state.telemetry.active_voices),
            f32::from(state.telemetry.active_voices) / 32.0,
            colors.status_success,
        ),
    ];

    for (idx, (label, value, frac, accent)) in entries.into_iter().enumerate() {
        let cy = col.origin.y + idx as f32 * (card_h + gap);
        let card = Rect::new(col.origin.x, cy, col.size.x, card_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [6.0; 4],
            fill: EpnoCanvasColors::draw2d(colors.card_bg),
            stroke: EpnoCanvasColors::draw2d(colors.border_subtle),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 10.0,
                card.origin.y + 5.0,
                card.size.x * 0.48,
                14.0,
            ),
            label,
            9.5,
            EpnoCanvasColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + card.size.x * 0.50,
                card.origin.y + 5.0,
                card.size.x * 0.45,
                14.0,
            ),
            &value,
            10.0,
            EpnoCanvasColors::draw2d(colors.text_primary),
        ));

        let bar_y = card.origin.y + card_h - 10.0;
        let bar_w = (card.size.x - 20.0).max(20.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(card.origin.x + 10.0, bar_y, bar_w, 4.0),
            radii: [2.0; 4],
            fill: EpnoCanvasColors::draw2d(colors.plot_bg),
            stroke: EpnoCanvasColors::draw2d_alpha(colors.border_subtle, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                card.origin.x + 10.0,
                bar_y,
                (bar_w * frac.clamp(0.04, 1.0)).max(4.0),
                4.0,
            ),
            radii: [2.0; 4],
            fill: EpnoCanvasColors::draw2d(accent),
            stroke: EpnoCanvasColors::draw2d_alpha(accent, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}
