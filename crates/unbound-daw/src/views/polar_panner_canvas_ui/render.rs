use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::polar_panner_canvas_ui::copy::{
    COPY_AXIS_BACK, COPY_AXIS_BACK_LEFT, COPY_AXIS_BACK_RIGHT, COPY_AXIS_FRONT,
    COPY_AXIS_FRONT_LEFT, COPY_AXIS_FRONT_RIGHT, COPY_AXIS_LEFT, COPY_AXIS_RIGHT,
    COPY_BINAURAL_OFF, COPY_BINAURAL_ON, COPY_CANVAS_SUBTITLE, COPY_CANVAS_TITLE, COPY_DISC_TITLE,
    COPY_ELEV_HIGH, COPY_ELEV_HORIZON, COPY_ELEV_LOW, COPY_ELEV_NADIR, COPY_ELEV_ZENITH,
    COPY_ELEVATION_TITLE, COPY_EMPTY_OBJECTS, COPY_FIELD_AZIMUTH, COPY_FIELD_DISTANCE,
    COPY_FIELD_ELEVATION, COPY_FIELD_SPREAD, COPY_FIELD_STATUS, COPY_INSPECTOR_TITLE,
    COPY_LEGEND_MUTED, COPY_LEGEND_OBJECT, COPY_LEGEND_SELECTED, COPY_LEGEND_SPREAD,
    COPY_LEGEND_TRAIL, COPY_LISTENER_LABEL, COPY_NO_SELECTION, COPY_STATUS_ACTIVE,
    COPY_STATUS_MUTED, COPY_STATUS_SELECTED, format_degrees, format_footer_objects,
    format_footer_trail, format_head_yaw_badge, format_layout_badge, format_object_display_name,
    format_ratio_percent,
};
use crate::views::polar_panner_canvas_ui::model::{
    Draw2dCommandList, MAX_POLAR_PANNER_CANVAS_PRIMITIVES, MAX_TRAIL_POINTS,
    MAX_VISIBLE_POLAR_OBJECTS, MIN_VIEWPORT_H, MIN_VIEWPORT_W, PolarObjectMarkerView,
    PolarPannerCanvasViewModel, PolarPannerRenderStats, clamp_elevation_deg, clamp_unit,
    elevation_to_arc_point, polar_to_disc_point, sanitize_viewport_dim, trail_coord_to_disc_point,
    wrap_azimuth_deg,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::StudioThemeTokens;

const OUTER_PAD: f32 = 12.0;
const SECTION_GAP: f32 = 8.0;
const HEADER_HEIGHT: f32 = 52.0;
const FOOTER_HEIGHT: f32 = 28.0;
const ARC_SEGMENTS: usize = 20;

const COMPASS_LABELS: &[(f32, &str)] = &[
    (0.0, COPY_AXIS_FRONT),
    (45.0, COPY_AXIS_FRONT_RIGHT),
    (90.0, COPY_AXIS_RIGHT),
    (135.0, COPY_AXIS_BACK_RIGHT),
    (180.0, COPY_AXIS_BACK),
    (-135.0, COPY_AXIS_BACK_LEFT),
    (-90.0, COPY_AXIS_LEFT),
    (-45.0, COPY_AXIS_FRONT_LEFT),
];

const ELEV_LABELS: &[(f32, &str)] = &[
    (90.0, COPY_ELEV_ZENITH),
    (45.0, COPY_ELEV_HIGH),
    (0.0, COPY_ELEV_HORIZON),
    (-45.0, COPY_ELEV_LOW),
    (-90.0, COPY_ELEV_NADIR),
];

const REFERENCE_BED_ANGLES: &[f32] = &[-30.0, 0.0, 30.0, -90.0, 90.0, -135.0, 135.0];

struct CanvasLayout {
    root: Rect,
    header: Rect,
    disc_panel: Rect,
    elev_panel: Rect,
    inspector_panel: Rect,
    footer: Rect,
    disc_center: Vec2,
    disc_radius: f32,
    elev_origin: Vec2,
    elev_radius: f32,
}

#[must_use]
const fn to_draw2d(color: Rgba8) -> Draw2dColor {
    color.to_draw2d()
}

#[must_use]
const fn transparent() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn push_panel(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
}

fn compute_layout(viewport_w: f32, viewport_h: f32) -> CanvasLayout {
    let w = sanitize_viewport_dim(viewport_w, MIN_VIEWPORT_W);
    let h = sanitize_viewport_dim(viewport_h, MIN_VIEWPORT_H);
    let root = Rect::new(0.0, 0.0, w, h);
    let inner_x = OUTER_PAD;
    let inner_w = (w - OUTER_PAD * 2.0).max(160.0);
    let header = Rect::new(inner_x, OUTER_PAD, inner_w, HEADER_HEIGHT);
    let footer_y = (h - OUTER_PAD - FOOTER_HEIGHT).max(HEADER_HEIGHT + OUTER_PAD + 40.0);
    let footer = Rect::new(inner_x, footer_y, inner_w, FOOTER_HEIGHT);

    let body_y = header.origin.y + header.size.y + SECTION_GAP;
    let body_h = (footer.origin.y - body_y - SECTION_GAP).max(120.0);
    let disc_w = (inner_w * 0.58 - SECTION_GAP * 0.5).max(120.0);
    let side_x = inner_x + disc_w + SECTION_GAP;
    let side_w = (inner_x + inner_w - side_x).max(100.0);

    let disc_panel = Rect::new(inner_x, body_y, disc_w, body_h);
    let elev_h = (body_h * 0.52 - SECTION_GAP * 0.5).max(70.0);
    let elev_panel = Rect::new(side_x, body_y, side_w, elev_h);
    let insp_y = elev_panel.origin.y + elev_panel.size.y + SECTION_GAP;
    let insp_h = (body_y + body_h - insp_y).max(52.0);
    let inspector_panel = Rect::new(side_x, insp_y, side_w, insp_h);

    let disc_avail_w = (disc_panel.size.x - 56.0).max(40.0);
    let disc_avail_h = (disc_panel.size.y - 68.0).max(40.0);
    let disc_radius = (disc_avail_w.min(disc_avail_h) * 0.5).max(20.0);
    let disc_center = Vec2::new(
        disc_panel.origin.x + disc_panel.size.x * 0.5,
        disc_panel.origin.y + 34.0 + disc_avail_h * 0.5,
    );

    let elev_avail_w = (elev_panel.size.x - 64.0).max(32.0);
    let elev_avail_h = (elev_panel.size.y - 46.0).max(32.0);
    let elev_radius = elev_avail_w.min(elev_avail_h * 0.5).max(16.0);
    let elev_origin = Vec2::new(
        elev_panel.origin.x + 22.0,
        elev_panel.origin.y + 28.0 + elev_avail_h * 0.5,
    );

    CanvasLayout {
        root,
        header,
        disc_panel,
        elev_panel,
        inspector_panel,
        footer,
        disc_center,
        disc_radius,
        elev_origin,
        elev_radius,
    }
}

fn push_header(
    cmds: &mut Draw2dCommandList,
    layout: &CanvasLayout,
    tokens: &StudioThemeTokens,
    vm: &PolarPannerCanvasViewModel,
) {
    push_panel(
        cmds,
        layout.header,
        8.0,
        to_draw2d(tokens.surface.panel),
        to_draw2d(tokens.border.subtle),
        1.0,
    );
    let text_x = layout.header.origin.x + 12.0;
    let badge_w = 132.0_f32;
    let yaw_w = 112.0_f32;
    let right_edge = layout.header.origin.x + layout.header.size.x - 10.0;
    let yaw_x = right_edge - yaw_w;
    let bin_x = yaw_x - SECTION_GAP - badge_w;
    let lay_x = bin_x - SECTION_GAP - badge_w;
    let title_w = (lay_x - text_x - 8.0).max(80.0);

    cmds.push(Draw2dCommand::text(
        Rect::new(text_x, layout.header.origin.y + 8.0, title_w, 18.0),
        COPY_CANVAS_TITLE,
        13.0,
        to_draw2d(tokens.text.primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(text_x, layout.header.origin.y + 27.0, title_w, 14.0),
        COPY_CANVAS_SUBTITLE,
        9.5,
        to_draw2d(tokens.text.secondary),
    ));

    let pill_y = layout.header.origin.y + 13.0;
    let pill_h = 26.0;
    if lay_x > text_x + 48.0 {
        let lay_rect = Rect::new(lay_x, pill_y, badge_w, pill_h);
        push_panel(
            cmds,
            lay_rect,
            6.0,
            to_draw2d(tokens.surface.card),
            to_draw2d(tokens.border.control_border),
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(lay_rect.origin.x + 8.0, pill_y + 6.0, badge_w - 16.0, 14.0),
            format_layout_badge(&vm.layout_label),
            9.5,
            to_draw2d(tokens.text.primary),
        ));
    }

    if bin_x > text_x + 24.0 {
        let bin_rect = Rect::new(bin_x, pill_y, badge_w, pill_h);
        let (fill, border, fg, label) = if vm.binaural_enabled {
            (
                tokens.status.success_soft,
                tokens.status.success,
                tokens.text.primary,
                COPY_BINAURAL_ON,
            )
        } else {
            (
                tokens.surface.card,
                tokens.border.control_border,
                tokens.text.secondary,
                COPY_BINAURAL_OFF,
            )
        };
        push_panel(cmds, bin_rect, 6.0, to_draw2d(fill), to_draw2d(border), 1.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(bin_rect.origin.x + 8.0, pill_y + 6.0, badge_w - 16.0, 14.0),
            label,
            9.5,
            to_draw2d(fg),
        ));
    }

    let yaw_rect = Rect::new(yaw_x, pill_y, yaw_w, pill_h);
    push_panel(
        cmds,
        yaw_rect,
        6.0,
        to_draw2d(tokens.lcd.background),
        to_draw2d(tokens.lcd.border),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(yaw_rect.origin.x + 8.0, pill_y + 6.0, yaw_w - 16.0, 14.0),
        format_head_yaw_badge(vm.head_yaw_deg),
        9.5,
        to_draw2d(tokens.lcd.primary_digits),
    ));
}

fn push_polar_disc(
    cmds: &mut Draw2dCommandList,
    layout: &CanvasLayout,
    tokens: &StudioThemeTokens,
    vm: &PolarPannerCanvasViewModel,
    visible_objects: &[PolarObjectMarkerView],
) {
    push_panel(
        cmds,
        layout.disc_panel,
        8.0,
        to_draw2d(tokens.surface.panel),
        to_draw2d(tokens.border.subtle),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.disc_panel.origin.x + 12.0,
            layout.disc_panel.origin.y + 8.0,
            layout.disc_panel.size.x - 24.0,
            16.0,
        ),
        COPY_DISC_TITLE,
        11.0,
        to_draw2d(tokens.text.primary),
    ));

    for (idx, scale) in [1.0_f32, 0.75, 0.50, 0.25].iter().enumerate() {
        let is_outer = idx == 0;
        cmds.push(Draw2dCommand::Circle {
            center: layout.disc_center,
            radius: layout.disc_radius * scale,
            fill: if is_outer {
                to_draw2d(tokens.surface.card)
            } else {
                transparent()
            },
            stroke: to_draw2d(if is_outer {
                tokens.border.strong
            } else {
                tokens.border.divider
            }),
            stroke_width: if is_outer { 1.4 } else { 0.85 },
            opacity: if is_outer { 1.0 } else { 0.72 },
        });
    }

    for &(angle_deg, label) in COMPASS_LABELS {
        let edge = polar_to_disc_point(layout.disc_center, layout.disc_radius, angle_deg, 1.0);
        let is_cardinal = (angle_deg.rem_euclid(90.0)).abs() < 0.1;
        cmds.push(Draw2dCommand::Line {
            start: layout.disc_center,
            end: edge,
            color: to_draw2d(if is_cardinal {
                tokens.border.control_border
            } else {
                tokens.border.subtle
            }),
            width: if is_cardinal { 1.0 } else { 0.75 },
            opacity: if is_cardinal { 0.75 } else { 0.45 },
        });
        let label_pt = polar_to_disc_point(
            layout.disc_center,
            layout.disc_radius + 14.0,
            angle_deg,
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(label_pt.x - 16.0, label_pt.y - 6.0, 32.0, 12.0),
            label,
            8.5,
            to_draw2d(tokens.text.secondary),
        ));
    }

    for &bed_angle in REFERENCE_BED_ANGLES {
        let sp = polar_to_disc_point(layout.disc_center, layout.disc_radius, bed_angle, 0.96);
        cmds.push(Draw2dCommand::Circle {
            center: sp,
            radius: 3.0,
            fill: to_draw2d(tokens.border.strong),
            stroke: transparent(),
            stroke_width: 0.0,
            opacity: 0.65,
        });
    }

    let trail_slice = if vm.trail_points.len() > MAX_TRAIL_POINTS {
        &vm.trail_points[..MAX_TRAIL_POINTS]
    } else {
        vm.trail_points.as_slice()
    };
    if trail_slice.len() >= 2 {
        let mut points = Vec::with_capacity(trail_slice.len());
        for &pt in trail_slice {
            points.push(trail_coord_to_disc_point(
                layout.disc_center,
                layout.disc_radius,
                pt,
            ));
        }
        cmds.push(Draw2dCommand::Polyline {
            points,
            color: to_draw2d(tokens.accent.hover),
            width: 1.6,
            closed: false,
            opacity: 0.85,
        });
        if let Some(&first) = trail_slice.first() {
            let p0 = trail_coord_to_disc_point(layout.disc_center, layout.disc_radius, first);
            cmds.push(Draw2dCommand::Circle {
                center: p0,
                radius: 2.8,
                fill: to_draw2d(tokens.accent.soft),
                stroke: to_draw2d(tokens.accent.primary),
                stroke_width: 1.0,
                opacity: 0.9,
            });
        }
    }

    let head_tip = polar_to_disc_point(layout.disc_center, 18.0, vm.head_yaw_deg, 1.0);
    cmds.push(Draw2dCommand::Line {
        start: layout.disc_center,
        end: head_tip,
        color: to_draw2d(tokens.accent.primary),
        width: 2.0,
        opacity: 0.95,
    });
    cmds.push(Draw2dCommand::Circle {
        center: layout.disc_center,
        radius: 6.5,
        fill: to_draw2d(tokens.accent.primary),
        stroke: to_draw2d(tokens.text.on_accent),
        stroke_width: 1.4,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.disc_center.x - 14.0,
            layout.disc_center.y + 9.0,
            28.0,
            12.0,
        ),
        COPY_LISTENER_LABEL,
        8.5,
        to_draw2d(tokens.text.secondary),
    ));

    if visible_objects.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.disc_center.x - 76.0,
                layout.disc_center.y - 36.0,
                152.0,
                16.0,
            ),
            COPY_EMPTY_OBJECTS,
            9.5,
            to_draw2d(tokens.text.disabled),
        ));
        return;
    }

    for (idx, obj) in visible_objects.iter().enumerate() {
        let pos = polar_to_disc_point(
            layout.disc_center,
            layout.disc_radius,
            obj.azimuth_deg,
            obj.distance_norm,
        );
        let spread = clamp_unit(obj.spread);
        let swatch = tokens.track_swatch(idx);
        let anchor_fill = if obj.muted {
            tokens.text.disabled
        } else if obj.selected {
            tokens.accent.primary
        } else {
            swatch.fill
        };
        let spread_radius = (8.0 + spread * (layout.disc_radius * 0.24)).max(8.0);
        if spread > 0.01 {
            cmds.push(Draw2dCommand::Circle {
                center: pos,
                radius: spread_radius,
                fill: to_draw2d(anchor_fill.with_alpha(if obj.selected { 54 } else { 30 })),
                stroke: transparent(),
                stroke_width: 0.0,
                opacity: 0.9,
            });
        }
        if obj.selected {
            cmds.push(Draw2dCommand::Line {
                start: layout.disc_center,
                end: pos,
                color: to_draw2d(tokens.accent.selection_border),
                width: 1.25,
                opacity: 0.8,
            });
            cmds.push(Draw2dCommand::Circle {
                center: pos,
                radius: 10.5,
                fill: transparent(),
                stroke: to_draw2d(tokens.border.focus_ring),
                stroke_width: 1.6,
                opacity: 1.0,
            });
        }
        cmds.push(Draw2dCommand::Circle {
            center: pos,
            radius: if obj.selected { 6.5 } else { 5.0 },
            fill: to_draw2d(anchor_fill),
            stroke: to_draw2d(if obj.selected {
                tokens.text.on_accent
            } else {
                tokens.border.strong
            }),
            stroke_width: 1.2,
            opacity: if obj.muted { 0.55 } else { 1.0 },
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(pos.x + 8.0, pos.y - 7.0, 56.0, 12.0),
            format_object_display_name(&obj.display_name),
            8.5,
            to_draw2d(if obj.muted {
                tokens.text.disabled
            } else {
                tokens.text.primary
            }),
        ));
    }
}

fn push_elevation_arc(
    cmds: &mut Draw2dCommandList,
    layout: &CanvasLayout,
    tokens: &StudioThemeTokens,
    visible_objects: &[PolarObjectMarkerView],
) {
    push_panel(
        cmds,
        layout.elev_panel,
        8.0,
        to_draw2d(tokens.surface.panel),
        to_draw2d(tokens.border.subtle),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.elev_panel.origin.x + 12.0,
            layout.elev_panel.origin.y + 8.0,
            layout.elev_panel.size.x - 24.0,
            16.0,
        ),
        COPY_ELEVATION_TITLE,
        11.0,
        to_draw2d(tokens.text.primary),
    ));

    for (idx, scale) in [1.0_f32, 0.65].iter().enumerate() {
        let mut pts = Vec::with_capacity(ARC_SEGMENTS + 1);
        for step in 0..=ARC_SEGMENTS {
            let deg = -90.0 + (180.0 * step as f32 / ARC_SEGMENTS as f32);
            pts.push(elevation_to_arc_point(
                layout.elev_origin,
                layout.elev_radius,
                deg,
                *scale,
            ));
        }
        cmds.push(Draw2dCommand::Polyline {
            points: pts,
            color: to_draw2d(if idx == 0 {
                tokens.border.strong
            } else {
                tokens.border.divider
            }),
            width: if idx == 0 { 1.3 } else { 0.85 },
            closed: false,
            opacity: if idx == 0 { 0.95 } else { 0.65 },
        });
    }

    for &(deg, label) in ELEV_LABELS {
        let end = elevation_to_arc_point(layout.elev_origin, layout.elev_radius, deg, 1.0);
        cmds.push(Draw2dCommand::Line {
            start: layout.elev_origin,
            end,
            color: to_draw2d(if deg.abs() < 0.1 {
                tokens.border.control_border
            } else {
                tokens.border.subtle
            }),
            width: if deg.abs() < 0.1 { 1.1 } else { 0.75 },
            opacity: if deg.abs() < 0.1 { 0.8 } else { 0.45 },
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(end.x + 6.0, end.y - 6.0, 32.0, 12.0),
            label,
            8.5,
            to_draw2d(tokens.text.secondary),
        ));
    }

    cmds.push(Draw2dCommand::Circle {
        center: layout.elev_origin,
        radius: 4.5,
        fill: to_draw2d(tokens.accent.primary),
        stroke: to_draw2d(tokens.text.on_accent),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (idx, obj) in visible_objects.iter().enumerate() {
        let pt = elevation_to_arc_point(
            layout.elev_origin,
            layout.elev_radius,
            obj.elevation_deg,
            obj.distance_norm,
        );
        let swatch = tokens.track_swatch(idx);
        let fill = if obj.muted {
            tokens.text.disabled
        } else if obj.selected {
            tokens.accent.primary
        } else {
            swatch.fill
        };
        if obj.selected {
            cmds.push(Draw2dCommand::Line {
                start: layout.elev_origin,
                end: pt,
                color: to_draw2d(tokens.accent.selection_border),
                width: 1.2,
                opacity: 0.8,
            });
            cmds.push(Draw2dCommand::Circle {
                center: pt,
                radius: 8.5,
                fill: transparent(),
                stroke: to_draw2d(tokens.border.focus_ring),
                stroke_width: 1.4,
                opacity: 1.0,
            });
        }
        cmds.push(Draw2dCommand::Circle {
            center: pt,
            radius: if obj.selected { 5.2 } else { 3.8 },
            fill: to_draw2d(fill),
            stroke: to_draw2d(tokens.border.strong),
            stroke_width: 1.0,
            opacity: if obj.muted { 0.5 } else { 0.95 },
        });
    }
}

fn push_inspector_panel(
    cmds: &mut Draw2dCommandList,
    layout: &CanvasLayout,
    tokens: &StudioThemeTokens,
    visible_objects: &[PolarObjectMarkerView],
) {
    push_panel(
        cmds,
        layout.inspector_panel,
        8.0,
        to_draw2d(tokens.surface.panel),
        to_draw2d(tokens.border.subtle),
        1.0,
    );
    let x = layout.inspector_panel.origin.x + 12.0;
    let y = layout.inspector_panel.origin.y + 8.0;
    let inner_w = (layout.inspector_panel.size.x - 24.0).max(60.0);

    cmds.push(Draw2dCommand::text(
        Rect::new(x, y, inner_w, 16.0),
        COPY_INSPECTOR_TITLE,
        11.0,
        to_draw2d(tokens.text.primary),
    ));

    let Some(selected) = visible_objects.iter().find(|obj| obj.selected) else {
        cmds.push(Draw2dCommand::text(
            Rect::new(x, y + 26.0, inner_w, 18.0),
            if visible_objects.is_empty() {
                COPY_EMPTY_OBJECTS
            } else {
                COPY_NO_SELECTION
            },
            9.5,
            to_draw2d(tokens.text.secondary),
        ));
        return;
    };

    let status_text = if selected.muted {
        COPY_STATUS_MUTED
    } else if selected.selected {
        COPY_STATUS_SELECTED
    } else {
        COPY_STATUS_ACTIVE
    };
    let status_bg = if selected.muted {
        tokens.status.warning_soft
    } else {
        tokens.accent.selection_fill
    };
    let status_border = if selected.muted {
        tokens.status.warning
    } else {
        tokens.accent.selection_border
    };

    let header_card = Rect::new(x, y + 22.0, inner_w, 26.0);
    push_panel(
        cmds,
        header_card,
        6.0,
        to_draw2d(status_bg),
        to_draw2d(status_border),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 8.0, y + 28.0, (inner_w - 86.0).max(40.0), 14.0),
        format_object_display_name(&selected.display_name),
        10.0,
        to_draw2d(tokens.text.primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(x + inner_w - 72.0, y + 28.0, 64.0, 14.0),
        format!("{COPY_FIELD_STATUS}：{status_text}"),
        9.0,
        to_draw2d(tokens.text.primary),
    ));

    let metrics = [
        (
            COPY_FIELD_AZIMUTH,
            format_degrees(wrap_azimuth_deg(selected.azimuth_deg)),
        ),
        (
            COPY_FIELD_ELEVATION,
            format_degrees(clamp_elevation_deg(selected.elevation_deg)),
        ),
        (
            COPY_FIELD_DISTANCE,
            format_ratio_percent(selected.distance_norm),
        ),
        (COPY_FIELD_SPREAD, format_ratio_percent(selected.spread)),
    ];
    let cell_w = ((inner_w - SECTION_GAP) * 0.5).max(44.0);
    let cell_h = 34.0;
    let grid_y = y + 56.0;
    for (idx, (label, value)) in metrics.iter().enumerate() {
        let col = (idx % 2) as f32;
        let row = (idx / 2) as f32;
        let rect = Rect::new(
            x + col * (cell_w + SECTION_GAP),
            grid_y + row * (cell_h + 6.0),
            cell_w,
            cell_h,
        );
        if rect.origin.y + rect.size.y
            > layout.inspector_panel.origin.y + layout.inspector_panel.size.y - 4.0
        {
            continue;
        }
        push_panel(
            cmds,
            rect,
            6.0,
            to_draw2d(tokens.lcd.background),
            to_draw2d(tokens.lcd.border),
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 4.0,
                rect.size.x - 16.0,
                11.0,
            ),
            *label,
            8.5,
            to_draw2d(tokens.lcd.secondary_label),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 16.0,
                rect.size.x - 16.0,
                14.0,
            ),
            value.clone(),
            10.5,
            to_draw2d(tokens.lcd.primary_digits),
        ));
    }
}

fn push_footer(
    cmds: &mut Draw2dCommandList,
    layout: &CanvasLayout,
    tokens: &StudioThemeTokens,
    rendered_count: usize,
    total_objects: usize,
    trail_count: usize,
) {
    push_panel(
        cmds,
        layout.footer,
        6.0,
        to_draw2d(tokens.surface.panel),
        to_draw2d(tokens.border.subtle),
        1.0,
    );
    let y = layout.footer.origin.y + 8.0;
    let legend = [
        (tokens.track_swatch(0).fill, COPY_LEGEND_OBJECT),
        (tokens.accent.primary, COPY_LEGEND_SELECTED),
        (tokens.accent.soft, COPY_LEGEND_SPREAD),
        (tokens.accent.hover, COPY_LEGEND_TRAIL),
        (tokens.text.disabled, COPY_LEGEND_MUTED),
    ];
    let mut lx = layout.footer.origin.x + 10.0;
    for (color, label) in legend {
        if lx + 68.0 > layout.footer.origin.x + layout.footer.size.x - 170.0 {
            break;
        }
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(lx + 4.0, y + 5.5),
            radius: 3.5,
            fill: to_draw2d(color),
            stroke: transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(lx + 11.0, y, 52.0, 12.0),
            label,
            8.5,
            to_draw2d(tokens.text.secondary),
        ));
        lx += 68.0;
    }

    let summary_text = format!(
        "{}  {}",
        format_footer_objects(rendered_count, total_objects),
        format_footer_trail(trail_count),
    );
    let summary_w = 188.0_f32;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (layout.footer.origin.x + layout.footer.size.x - summary_w - 8.0)
                .max(layout.footer.origin.x + 8.0),
            y,
            summary_w,
            12.0,
        ),
        summary_text,
        8.5,
        to_draw2d(tokens.text.primary),
    ));
}

#[must_use]
pub fn build_polar_panner_canvas_draw_list(
    vm: &PolarPannerCanvasViewModel,
    viewport_w: f32,
    viewport_h: f32,
) -> (Draw2dCommandList, PolarPannerRenderStats) {
    let tokens = StudioThemeTokens::for_theme(vm.theme_id);
    let layout = compute_layout(viewport_w, viewport_h);
    let visible_objects = if vm.objects.len() > MAX_VISIBLE_POLAR_OBJECTS {
        &vm.objects[..MAX_VISIBLE_POLAR_OBJECTS]
    } else {
        vm.objects.as_slice()
    };
    let rendered_trail_count = vm.trail_points.len().min(MAX_TRAIL_POINTS);

    let mut cmds = Draw2dCommandList::with_capacity(280);
    push_panel(
        &mut cmds,
        layout.root,
        10.0,
        to_draw2d(tokens.surface.canvas),
        to_draw2d(tokens.border.subtle),
        1.0,
    );
    push_header(&mut cmds, &layout, tokens, vm);
    push_polar_disc(&mut cmds, &layout, tokens, vm, visible_objects);
    push_elevation_arc(&mut cmds, &layout, tokens, visible_objects);
    push_inspector_panel(&mut cmds, &layout, tokens, visible_objects);
    push_footer(
        &mut cmds,
        &layout,
        tokens,
        visible_objects.len(),
        vm.objects.len(),
        rendered_trail_count,
    );

    if cmds.len() > MAX_POLAR_PANNER_CANVAS_PRIMITIVES {
        cmds.truncate(MAX_POLAR_PANNER_CANVAS_PRIMITIVES);
    }

    let stats = PolarPannerRenderStats {
        primitive_count: cmds.len(),
        rendered_object_count: visible_objects.len(),
        theme_id: vm.theme_id,
    };
    (cmds, stats)
}
