use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::spatial_dome_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BTN_ACTIVE, COPY_BTN_ADD_KEYFRAME, COPY_BTN_MUTE,
    COPY_BTN_REMOVE_KEYFRAME, COPY_CARDINAL_BACK, COPY_CARDINAL_FRONT, COPY_CARDINAL_HORIZON,
    COPY_CARDINAL_LEFT, COPY_CARDINAL_RIGHT, COPY_CARDINAL_ZENITH, COPY_INSPECTOR_HEADING,
    COPY_LABEL_AZIMUTH, COPY_LABEL_DISTANCE, COPY_LABEL_ELEVATION, COPY_LABEL_INTERP,
    COPY_LABEL_KEYFRAMES, COPY_LABEL_SPREAD, COPY_LABEL_TYPE, COPY_LEGEND_ANCHOR,
    COPY_LEGEND_OBJECT, COPY_LEGEND_PATH, COPY_LEGEND_SELECTED, COPY_LISTENER_LABEL,
    COPY_NO_SELECTION, COPY_TIMELINE_HEADING, COPY_TIMELINE_HINT, COPY_TOGGLE_ANCHORS,
    COPY_TOGGLE_TRAJECTORY, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE, format_azimuth_readout,
    format_bar_tick_label, format_distance_readout, format_elevation_readout,
    format_keyframe_count_badge, format_object_count_badge, format_playhead_readout,
    format_spread_readout, interp_mode_label, layout_kind_label, node_kind_label, view_mode_label,
};
use crate::views::spatial_dome_ui::projection::{
    DomeViewMode, dome_origin_and_radius, project_dome_point, project_ground_shadow,
    unproject_dome_point,
};
use crate::views::spatial_dome_ui::state::{
    BedLayoutKind, Draw2dContext, Draw2dRect, MAX_DOME_GRID_AND_ANCHORS_PRIMITIVES,
    MAX_OBJECTS_AND_DROPS_PRIMITIVES, MAX_SPATIAL_OBJECTS, MAX_TRAJECTORY_AND_TIMELINE_PRIMITIVES,
    SPATIAL_DOME_MAX_PRIMITIVES, SpatialDomeEvent, SpatialDomeLayoutMetrics,
    SpatialDomeRenderStats, SpatialDomeUiState, TrajectoryInterpMode,
};
use crate::views::spatial_dome_ui::theme_bridge::SpatialDomeColors;
use crate::views::studio_theme::ssot::StudioThemeTokens;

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

pub const KEY_SPATIAL_DOME_ROOT: u64 = canvas_key("daw_spatial_dome_root");
pub const KEY_SPATIAL_DOME_CANVAS: u64 = canvas_key("daw_spatial_dome_canvas");

const OBJECT_HIT_RADIUS_PX: f32 = 18.0;
const DOME_ARC_SEGMENTS: usize = 20;
const TRAJECTORY_SAMPLES_SELECTED: usize = 16;
const TRAJECTORY_SAMPLES_UNSELECTED: usize = 8;

pub struct SpatialDomeView;

impl SpatialDomeView {
    pub fn render(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        ui_state: &SpatialDomeUiState,
    ) -> usize {
        Self::render_with_stats(ctx, rect, theme, ui_state).total_primitives
    }

    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        ui_state: &SpatialDomeUiState,
    ) -> SpatialDomeRenderStats {
        let start_len = ctx.len();
        let layout = SpatialDomeLayoutMetrics::compute(rect);
        let colors = SpatialDomeColors::from_tokens(theme);

        let stage1 = push_header_dome_grid_and_anchors(ui_state, &layout, &colors, ctx);
        let stage2 = push_objects_and_drop_lines(ui_state, &layout, &colors, ctx);
        let stage3 = push_trajectories_and_timeline(ui_state, &layout, &colors, ctx);

        let total_drawn = ctx.len().saturating_sub(start_len);
        let capped_total = if total_drawn > SPATIAL_DOME_MAX_PRIMITIVES {
            ctx.truncate(start_len + SPATIAL_DOME_MAX_PRIMITIVES);
            SPATIAL_DOME_MAX_PRIMITIVES
        } else {
            total_drawn
        };

        SpatialDomeRenderStats {
            total_primitives: capped_total,
            dome_grid_and_anchors_primitives: stage1,
            objects_and_drops_primitives: stage2,
            trajectory_and_timeline_primitives: stage3,
        }
    }

    pub fn handle_pointer_event(
        rect: Draw2dRect,
        pointer_pos: [f32; 2],
        pressed: bool,
        released: bool,
        ui_state: &mut SpatialDomeUiState,
    ) -> Vec<SpatialDomeEvent> {
        let mut events = Vec::new();
        let px = pointer_pos[0];
        let py = pointer_pos[1];
        if !px.is_finite() || !py.is_finite() {
            return events;
        }

        let layout = SpatialDomeLayoutMetrics::compute(rect);

        if released {
            ui_state.dragging_object_id = None;
            return events;
        }

        if !pressed {
            if let Some(drag_id) = ui_state.dragging_object_id
                && let Some(obj) = ui_state.objects.iter().find(|o| o.id == drag_id)
            {
                let (az, el) = unproject_dome_point(
                    layout.dome_plot_rect,
                    ui_state.view_mode,
                    px,
                    py,
                    obj.position.azimuth_deg,
                    obj.position.elevation_deg,
                );
                events.push(SpatialDomeEvent::DragObjectPosition {
                    id: drag_id,
                    azimuth_deg: az,
                    elevation_deg: el,
                });
            }
            return events;
        }

        for (idx, mode) in DomeViewMode::ALL.iter().copied().enumerate() {
            if rect_contains(layout.view_mode_btn_rects[idx], px, py) {
                events.push(SpatialDomeEvent::SelectViewMode(mode));
                return events;
            }
        }

        for (idx, kind) in BedLayoutKind::ALL.iter().copied().enumerate() {
            if rect_contains(layout.layout_btn_rects[idx], px, py) {
                events.push(SpatialDomeEvent::SelectLayout(kind));
                return events;
            }
        }

        if rect_contains(layout.trajectory_toggle_rect, px, py) {
            events.push(SpatialDomeEvent::ToggleTrajectoryOverlay(
                !ui_state.show_trajectories,
            ));
            return events;
        }

        if rect_contains(layout.anchor_toggle_rect, px, py) {
            events.push(SpatialDomeEvent::ToggleSpeakerAnchors(
                !ui_state.show_speaker_anchors,
            ));
            return events;
        }

        if rect_contains(layout.spread_slider_rect, px, py)
            && let Some(sel_id) = ui_state.selected_object_id
        {
            let norm = slider_x_norm(layout.spread_slider_rect, px);
            events.push(SpatialDomeEvent::AdjustObjectSpread {
                id: sel_id,
                spread: norm,
            });
            return events;
        }

        if rect_contains(layout.mute_btn_rect, px, py)
            && let Some(sel_id) = ui_state.selected_object_id
        {
            events.push(SpatialDomeEvent::ToggleObjectMute(sel_id));
            return events;
        }

        for (idx, mode) in TrajectoryInterpMode::ALL.iter().copied().enumerate() {
            if rect_contains(layout.interp_btn_rects[idx], px, py)
                && let Some(sel_id) = ui_state.selected_object_id
            {
                events.push(SpatialDomeEvent::SetInterpMode {
                    object_id: sel_id,
                    mode,
                });
                return events;
            }
        }

        if rect_contains(layout.add_keyframe_btn_rect, px, py)
            && let Some(sel_id) = ui_state.selected_object_id
        {
            events.push(SpatialDomeEvent::AddKeyframe {
                object_id: sel_id,
                tick: ui_state.playhead_tick,
            });
            return events;
        }

        if rect_contains(layout.remove_keyframe_btn_rect, px, py)
            && let Some(sel_id) = ui_state.selected_object_id
            && let Some(obj) = ui_state.objects.iter().find(|o| o.id == sel_id)
            && !obj.trajectory.is_empty()
        {
            events.push(SpatialDomeEvent::RemoveKeyframe {
                object_id: sel_id,
                keyframe_index: obj.trajectory.len() - 1,
            });
            return events;
        }

        if rect_contains(layout.timeline_track_rect, px, py) {
            let norm = slider_x_norm(layout.timeline_track_rect, px) as f64;
            let tick = (norm * ui_state.timeline_end_tick as f64).round() as u64;
            events.push(SpatialDomeEvent::SeekPlayhead(
                tick.min(ui_state.timeline_end_tick),
            ));
            return events;
        }

        if rect_contains(layout.dome_plot_rect, px, py) {
            let hit_r2 = OBJECT_HIT_RADIUS_PX * OBJECT_HIT_RADIUS_PX;
            let mut best_hit: Option<(u32, f32)> = None;
            for obj in ui_state.objects.iter().take(MAX_SPATIAL_OBJECTS) {
                let p = project_dome_point(
                    layout.dome_plot_rect,
                    ui_state.view_mode,
                    obj.position.azimuth_deg,
                    obj.position.elevation_deg,
                    obj.position.norm_radius(),
                );
                let d2 = dist_sq(px, py, p.x, p.y);
                if d2 <= hit_r2 && best_hit.is_none_or(|(_, best_d2)| d2 < best_d2) {
                    best_hit = Some((obj.id, d2));
                }
            }
            if let Some((hit_id, _)) = best_hit {
                ui_state.selected_object_id = Some(hit_id);
                ui_state.dragging_object_id = Some(hit_id);
                events.push(SpatialDomeEvent::SelectObject(hit_id));
                return events;
            }
            if let Some(sel_id) = ui_state.selected_object_id
                && let Some(obj) = ui_state.objects.iter().find(|o| o.id == sel_id)
            {
                let (az, el) = unproject_dome_point(
                    layout.dome_plot_rect,
                    ui_state.view_mode,
                    px,
                    py,
                    obj.position.azimuth_deg,
                    obj.position.elevation_deg,
                );
                ui_state.dragging_object_id = Some(sel_id);
                events.push(SpatialDomeEvent::DragObjectPosition {
                    id: sel_id,
                    azimuth_deg: az,
                    elevation_deg: el,
                });
            }
        }

        events
    }
}

pub fn build_spatial_dome_view(
    theme: &StudioThemeTokens,
    ui_state: &SpatialDomeUiState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> SpatialDomeRenderStats {
    let rect = Rect::new(0.0, 0.0, width_px.max(640.0), height_px.max(480.0));
    let colors = SpatialDomeColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let stats = SpatialDomeView::render_with_stats(&mut cmds, rect, theme, ui_state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_SPATIAL_DOME_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SPATIAL_DOME_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_SPATIAL_DOME_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_SPATIAL_DOME_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats
}

fn push_header_dome_grid_and_anchors(
    ui_state: &SpatialDomeUiState,
    layout: &SpatialDomeLayoutMetrics,
    colors: &SpatialDomeColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [10.0; 4],
        fill: SpatialDomeColors::draw2d(colors.canvas_bg),
        stroke: SpatialDomeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: SpatialDomeColors::draw2d(colors.panel_bg),
        stroke: SpatialDomeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_w =
        (layout.view_mode_btn_rects[0].origin.x - layout.header_rect.origin.x - 18.0).max(120.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 8.0,
            title_w,
            18.0,
        ),
        COPY_VIEW_TITLE,
        13.0,
        SpatialDomeColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 25.0,
            title_w,
            14.0,
        ),
        COPY_VIEW_SUBTITLE,
        9.5,
        SpatialDomeColors::draw2d(colors.text_secondary),
    ));

    for (idx, mode) in DomeViewMode::ALL.iter().copied().enumerate() {
        push_pill(
            layout.view_mode_btn_rects[idx],
            view_mode_label(mode),
            ui_state.view_mode == mode,
            colors,
            cmds,
        );
    }

    for (idx, kind) in BedLayoutKind::ALL.iter().copied().enumerate() {
        push_pill(
            layout.layout_btn_rects[idx],
            layout_kind_label(kind),
            ui_state.layout_kind == kind,
            colors,
            cmds,
        );
    }

    push_pill(
        layout.trajectory_toggle_rect,
        COPY_TOGGLE_TRAJECTORY,
        ui_state.show_trajectories,
        colors,
        cmds,
    );
    push_pill(
        layout.anchor_toggle_rect,
        COPY_TOGGLE_ANCHORS,
        ui_state.show_speaker_anchors,
        colors,
        cmds,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.count_badge_rect,
        radii: [6.0; 4],
        fill: SpatialDomeColors::draw2d(colors.lcd_bg),
        stroke: SpatialDomeColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.count_badge_rect.origin.x + 8.0,
            layout.count_badge_rect.origin.y + 6.0,
            (layout.count_badge_rect.size.x - 16.0).max(40.0),
            16.0,
        ),
        format_object_count_badge(
            ui_state.objects.len().min(MAX_SPATIAL_OBJECTS),
            MAX_SPATIAL_OBJECTS,
        ),
        10.0,
        SpatialDomeColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.dome_panel_rect,
        radii: [8.0; 4],
        fill: SpatialDomeColors::draw2d(colors.dome_surface),
        stroke: SpatialDomeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.dome_panel_rect.origin.x + 12.0,
            layout.dome_panel_rect.origin.y + 8.0,
            240.0,
            16.0,
        ),
        format!(
            "{} · {}",
            view_mode_label(ui_state.view_mode),
            layout_kind_label(ui_state.layout_kind)
        ),
        11.0,
        SpatialDomeColors::draw2d(colors.text_primary),
    ));

    push_dome_grid(layout.dome_plot_rect, ui_state.view_mode, colors, cmds);

    if ui_state.show_speaker_anchors {
        for speaker in ui_state.layout_kind.speakers() {
            let sp = project_dome_point(
                layout.dome_plot_rect,
                ui_state.view_mode,
                speaker.azimuth_deg,
                speaker.elevation_deg,
                0.96,
            );
            if speaker.elevation_deg.abs() > 1.0 {
                let ground = project_ground_shadow(
                    layout.dome_plot_rect,
                    ui_state.view_mode,
                    speaker.azimuth_deg,
                    speaker.elevation_deg,
                    0.96,
                );
                cmds.push(Draw2dCommand::Line {
                    start: ground,
                    end: sp,
                    color: SpatialDomeColors::draw2d(colors.grid_major),
                    width: 1.0,
                    opacity: 0.55,
                });
            }
            let fill = if speaker.is_lfe {
                colors.anchor_lfe
            } else {
                colors.anchor_fill
            };
            cmds.push(Draw2dCommand::Circle {
                center: sp,
                radius: if speaker.is_lfe { 5.5 } else { 4.8 },
                fill: SpatialDomeColors::draw2d(fill.with_alpha(175)),
                stroke: SpatialDomeColors::draw2d(colors.border_strong),
                stroke_width: 1.0,
                opacity: 0.92,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(sp.x - 14.0, sp.y - 17.0, 28.0, 12.0),
                speaker.label,
                9.0,
                SpatialDomeColors::draw2d(colors.text_secondary),
            ));
        }
    }

    let listener = project_dome_point(layout.dome_plot_rect, ui_state.view_mode, 0.0, 0.0, 0.0);
    cmds.push(Draw2dCommand::Circle {
        center: listener,
        radius: 6.5,
        fill: SpatialDomeColors::draw2d(colors.listener_fill),
        stroke: SpatialDomeColors::draw2d(colors.text_on_accent),
        stroke_width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(listener.x - 18.0, listener.y + 8.0, 38.0, 13.0),
        COPY_LISTENER_LABEL,
        9.0,
        SpatialDomeColors::draw2d(colors.text_secondary),
    ));

    push_dome_legend(layout.dome_panel_rect, colors, cmds);
    push_inspector_panel(ui_state, layout, colors, cmds);

    let drawn = cmds.len().saturating_sub(start_len);
    if drawn > MAX_DOME_GRID_AND_ANCHORS_PRIMITIVES {
        cmds.truncate(start_len + MAX_DOME_GRID_AND_ANCHORS_PRIMITIVES);
        MAX_DOME_GRID_AND_ANCHORS_PRIMITIVES
    } else {
        drawn
    }
}

fn push_dome_grid(
    plot: Rect,
    mode: DomeViewMode,
    colors: &SpatialDomeColors,
    cmds: &mut Draw2dContext,
) {
    let (origin, radius) = dome_origin_and_radius(plot, mode);
    match mode {
        DomeViewMode::TopDown => {
            for (scale, is_major) in [(1.0_f32, true), (0.68, false), (0.36, false)] {
                cmds.push(Draw2dCommand::Circle {
                    center: origin,
                    radius: radius * scale,
                    fill: SpatialDomeColors::draw2d(colors.card_bg.with_alpha(if is_major {
                        90
                    } else {
                        0
                    })),
                    stroke: SpatialDomeColors::draw2d(if is_major {
                        colors.border_strong
                    } else {
                        colors.grid_minor
                    }),
                    stroke_width: if is_major { 1.4 } else { 0.9 },
                    opacity: if is_major { 0.95 } else { 0.65 },
                });
            }
            for az in [0.0_f64, 90.0, 45.0, -45.0] {
                let p1 = project_dome_point(plot, mode, az, 0.0, 1.0);
                let p2 = project_dome_point(plot, mode, az + 180.0, 0.0, 1.0);
                cmds.push(Draw2dCommand::Line {
                    start: p1,
                    end: p2,
                    color: SpatialDomeColors::draw2d(
                        if az.abs() < 1.0 || (az - 90.0).abs() < 1.0 {
                            colors.grid_major
                        } else {
                            colors.grid_minor
                        },
                    ),
                    width: if az.abs() < 1.0 || (az - 90.0).abs() < 1.0 {
                        1.0
                    } else {
                        0.7
                    },
                    opacity: 0.6,
                });
            }
            cmds.push(Draw2dCommand::text(
                Rect::new(origin.x - 18.0, origin.y - radius - 18.0, 42.0, 13.0),
                COPY_CARDINAL_FRONT,
                9.5,
                SpatialDomeColors::draw2d(colors.text_secondary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(origin.x - 24.0, origin.y + radius + 5.0, 52.0, 13.0),
                COPY_CARDINAL_BACK,
                9.5,
                SpatialDomeColors::draw2d(colors.text_secondary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(origin.x - radius - 42.0, origin.y - 7.0, 40.0, 13.0),
                COPY_CARDINAL_LEFT,
                9.5,
                SpatialDomeColors::draw2d(colors.text_secondary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(origin.x + radius + 5.0, origin.y - 7.0, 40.0, 13.0),
                COPY_CARDINAL_RIGHT,
                9.5,
                SpatialDomeColors::draw2d(colors.text_secondary),
            ));
        }
        DomeViewMode::Side => {
            for (scale, is_major) in [(1.0_f32, true), (0.66, false), (0.35, false)] {
                let mut arc = Vec::with_capacity(DOME_ARC_SEGMENTS + 1);
                for i in 0..=DOME_ARC_SEGMENTS {
                    let ang = std::f32::consts::PI * (i as f32) / (DOME_ARC_SEGMENTS as f32);
                    arc.push(Vec2::new(
                        origin.x - ang.cos() * radius * scale,
                        origin.y - ang.sin() * radius * scale,
                    ));
                }
                cmds.push(Draw2dCommand::Polyline {
                    points: arc,
                    color: SpatialDomeColors::draw2d(if is_major {
                        colors.border_strong
                    } else {
                        colors.grid_minor
                    }),
                    width: if is_major { 1.4 } else { 0.9 },
                    closed: false,
                    opacity: if is_major { 0.95 } else { 0.65 },
                });
            }
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(origin.x - radius, origin.y),
                end: Vec2::new(origin.x + radius, origin.y),
                color: SpatialDomeColors::draw2d(colors.border_strong),
                width: 1.2,
                opacity: 0.85,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(origin.x, origin.y),
                end: Vec2::new(origin.x, origin.y - radius),
                color: SpatialDomeColors::draw2d(colors.grid_major),
                width: 1.0,
                opacity: 0.65,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(origin.x - 20.0, origin.y - radius - 18.0, 46.0, 13.0),
                COPY_CARDINAL_ZENITH,
                9.5,
                SpatialDomeColors::draw2d(colors.text_secondary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(origin.x - radius - 42.0, origin.y - 7.0, 40.0, 13.0),
                COPY_CARDINAL_LEFT,
                9.5,
                SpatialDomeColors::draw2d(colors.text_secondary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(origin.x + radius + 6.0, origin.y - 7.0, 40.0, 13.0),
                COPY_CARDINAL_RIGHT,
                9.5,
                SpatialDomeColors::draw2d(colors.text_secondary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(origin.x - 22.0, origin.y + 8.0, 48.0, 13.0),
                COPY_CARDINAL_HORIZON,
                9.5,
                SpatialDomeColors::draw2d(colors.text_secondary),
            ));
        }
        DomeViewMode::Isometric => {
            let mut base_ring = Vec::with_capacity(DOME_ARC_SEGMENTS + 1);
            for i in 0..=DOME_ARC_SEGMENTS {
                let az = -180.0 + (360.0 * i as f64) / DOME_ARC_SEGMENTS as f64;
                base_ring.push(project_dome_point(plot, mode, az, 0.0, 1.0));
            }
            cmds.push(Draw2dCommand::Polyline {
                points: base_ring,
                color: SpatialDomeColors::draw2d(colors.border_strong),
                width: 1.4,
                closed: true,
                opacity: 0.9,
            });

            let mut mid_ring = Vec::with_capacity(DOME_ARC_SEGMENTS + 1);
            for i in 0..=DOME_ARC_SEGMENTS {
                let az = -180.0 + (360.0 * i as f64) / DOME_ARC_SEGMENTS as f64;
                mid_ring.push(project_dome_point(plot, mode, az, 45.0, 1.0));
            }
            cmds.push(Draw2dCommand::Polyline {
                points: mid_ring,
                color: SpatialDomeColors::draw2d(colors.grid_minor),
                width: 1.0,
                closed: true,
                opacity: 0.65,
            });

            for base_az in [0.0_f64, 90.0] {
                let mut meridian = Vec::with_capacity(DOME_ARC_SEGMENTS + 1);
                for i in 0..=DOME_ARC_SEGMENTS {
                    let t = (i as f64) / DOME_ARC_SEGMENTS as f64;
                    let el = if t <= 0.5 {
                        t * 180.0
                    } else {
                        (1.0 - t) * 180.0
                    };
                    let az = if t <= 0.5 { base_az } else { base_az + 180.0 };
                    meridian.push(project_dome_point(plot, mode, az, el, 1.0));
                }
                cmds.push(Draw2dCommand::Polyline {
                    points: meridian,
                    color: SpatialDomeColors::draw2d(colors.grid_major),
                    width: 1.0,
                    closed: false,
                    opacity: 0.68,
                });
            }

            let zenith = project_dome_point(plot, mode, 0.0, 90.0, 1.0);
            cmds.push(Draw2dCommand::Line {
                start: origin,
                end: zenith,
                color: SpatialDomeColors::draw2d(colors.grid_minor),
                width: 0.9,
                opacity: 0.55,
            });
            let front = project_dome_point(plot, mode, 0.0, 0.0, 1.06);
            let left = project_dome_point(plot, mode, 90.0, 0.0, 1.08);
            let right = project_dome_point(plot, mode, -90.0, 0.0, 1.08);
            cmds.push(Draw2dCommand::text(
                Rect::new(zenith.x - 20.0, zenith.y - 16.0, 44.0, 13.0),
                COPY_CARDINAL_ZENITH,
                9.5,
                SpatialDomeColors::draw2d(colors.text_secondary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(front.x - 18.0, front.y - 14.0, 40.0, 13.0),
                COPY_CARDINAL_FRONT,
                9.0,
                SpatialDomeColors::draw2d(colors.text_secondary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(left.x - 28.0, left.y - 4.0, 42.0, 13.0),
                COPY_CARDINAL_LEFT,
                9.0,
                SpatialDomeColors::draw2d(colors.text_secondary),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(right.x - 8.0, right.y - 4.0, 42.0, 13.0),
                COPY_CARDINAL_RIGHT,
                9.0,
                SpatialDomeColors::draw2d(colors.text_secondary),
            ));
        }
    }
}

fn push_dome_legend(panel: Rect, colors: &SpatialDomeColors, cmds: &mut Draw2dContext) {
    let y = panel.origin.y + panel.size.y - 20.0;
    let x = panel.origin.x + 12.0;
    let items = [
        (colors.accent_primary, COPY_LEGEND_OBJECT, 0.0_f32),
        (colors.selection_border, COPY_LEGEND_SELECTED, 76.0),
        (colors.trajectory_primary, COPY_LEGEND_PATH, 154.0),
        (colors.anchor_fill, COPY_LEGEND_ANCHOR, 232.0),
    ];
    for (color, label, offset) in items {
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(x + offset + 5.0, y + 6.0),
            radius: 3.8,
            fill: SpatialDomeColors::draw2d(color),
            stroke: SpatialDomeColors::draw2d(colors.border_strong),
            stroke_width: 0.7,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + offset + 13.0, y, 60.0, 13.0),
            label,
            9.0,
            SpatialDomeColors::draw2d(colors.text_secondary),
        ));
    }
}

fn push_inspector_panel(
    ui_state: &SpatialDomeUiState,
    layout: &SpatialDomeLayoutMetrics,
    colors: &SpatialDomeColors,
    cmds: &mut Draw2dContext,
) {
    let ins = layout.inspector_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: ins,
        radii: [8.0; 4],
        fill: SpatialDomeColors::draw2d(colors.panel_bg),
        stroke: SpatialDomeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            ins.origin.x + 14.0,
            ins.origin.y + 10.0,
            ins.size.x - 28.0,
            18.0,
        ),
        COPY_INSPECTOR_HEADING,
        12.0,
        SpatialDomeColors::draw2d(colors.text_primary),
    ));

    let Some(selected) = ui_state.selected_object() else {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                ins.origin.x + 14.0,
                ins.origin.y + 42.0,
                ins.size.x - 28.0,
                16.0,
            ),
            COPY_NO_SELECTION,
            10.5,
            SpatialDomeColors::draw2d(colors.text_secondary),
        ));
        return;
    };

    let swatch = colors.object_color(selected.color_slot);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(ins.origin.x + 22.0, ins.origin.y + 46.0),
        radius: 6.0,
        fill: SpatialDomeColors::draw2d(swatch),
        stroke: SpatialDomeColors::draw2d(colors.text_on_accent),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            ins.origin.x + 34.0,
            ins.origin.y + 38.0,
            ins.size.x - 48.0,
            18.0,
        ),
        selected.name.clone(),
        12.0,
        SpatialDomeColors::draw2d(colors.text_primary),
    ));

    let rows = [
        (COPY_LABEL_TYPE, node_kind_label(selected.kind).to_string()),
        (
            COPY_LABEL_AZIMUTH,
            format_azimuth_readout(selected.position.azimuth_deg),
        ),
        (
            COPY_LABEL_ELEVATION,
            format_elevation_readout(selected.position.elevation_deg),
        ),
        (
            COPY_LABEL_DISTANCE,
            format_distance_readout(selected.position.distance_m),
        ),
        (
            COPY_LABEL_KEYFRAMES,
            format_keyframe_count_badge(selected.trajectory.len()),
        ),
    ];

    for (idx, (label, value)) in rows.iter().enumerate() {
        let ry = ins.origin.y + 68.0 + (idx as f32) * 24.0;
        cmds.push(Draw2dCommand::text(
            Rect::new(ins.origin.x + 14.0, ry, 68.0, 15.0),
            *label,
            10.0,
            SpatialDomeColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(ins.origin.x + 84.0, ry, (ins.size.x - 98.0).max(80.0), 15.0),
            value.clone(),
            10.5,
            SpatialDomeColors::draw2d(colors.text_primary),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.spread_slider_rect.origin.x,
            layout.spread_slider_rect.origin.y - 16.0,
            layout.spread_slider_rect.size.x * 0.52,
            14.0,
        ),
        COPY_LABEL_SPREAD,
        10.0,
        SpatialDomeColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.spread_slider_rect.origin.x + layout.spread_slider_rect.size.x * 0.52,
            layout.spread_slider_rect.origin.y - 16.0,
            layout.spread_slider_rect.size.x * 0.48,
            14.0,
        ),
        format_spread_readout(selected.spread),
        10.0,
        SpatialDomeColors::draw2d(colors.text_primary),
    ));
    let track = Rect::new(
        layout.spread_slider_rect.origin.x,
        layout.spread_slider_rect.origin.y + 7.0,
        layout.spread_slider_rect.size.x,
        8.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [4.0; 4],
        fill: SpatialDomeColors::draw2d(colors.card_bg),
        stroke: SpatialDomeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let norm = selected.spread.clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            track.origin.x,
            track.origin.y,
            (track.size.x * norm).max(4.0),
            track.size.y,
        ),
        radii: [4.0; 4],
        fill: SpatialDomeColors::draw2d(colors.accent_primary),
        stroke: SpatialDomeColors::draw2d(colors.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(track.origin.x + track.size.x * norm, track.origin.y + 4.0),
        radius: 6.0,
        fill: SpatialDomeColors::draw2d(colors.text_on_accent),
        stroke: SpatialDomeColors::draw2d(colors.accent_primary),
        stroke_width: 2.0,
        opacity: 1.0,
    });

    let mute_label = if selected.muted {
        COPY_BTN_MUTE
    } else {
        COPY_BTN_ACTIVE
    };
    push_pill(
        layout.mute_btn_rect,
        mute_label,
        selected.muted,
        colors,
        cmds,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(
            ins.origin.x + 14.0,
            ins.origin.y + 284.0,
            ins.size.x - 28.0,
            14.0,
        ),
        COPY_LABEL_INTERP,
        10.0,
        SpatialDomeColors::draw2d(colors.text_secondary),
    ));
    let active_interp = selected.active_interp_mode();
    for (idx, mode) in TrajectoryInterpMode::ALL.iter().copied().enumerate() {
        push_pill(
            layout.interp_btn_rects[idx],
            interp_mode_label(mode),
            active_interp == mode,
            colors,
            cmds,
        );
    }
}

fn push_objects_and_drop_lines(
    ui_state: &SpatialDomeUiState,
    layout: &SpatialDomeLayoutMetrics,
    colors: &SpatialDomeColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();
    let plot = layout.dome_plot_rect;

    for obj in ui_state.objects.iter().take(MAX_SPATIAL_OBJECTS) {
        if cmds.len().saturating_sub(start_len) + 8 > MAX_OBJECTS_AND_DROPS_PRIMITIVES {
            break;
        }
        let is_selected = ui_state.selected_object_id == Some(obj.id);
        let p = project_dome_point(
            plot,
            ui_state.view_mode,
            obj.position.azimuth_deg,
            obj.position.elevation_deg,
            obj.position.norm_radius(),
        );
        let ground = project_ground_shadow(
            plot,
            ui_state.view_mode,
            obj.position.azimuth_deg,
            obj.position.elevation_deg,
            obj.position.norm_radius(),
        );
        let base_color = if obj.muted {
            colors.text_disabled
        } else {
            colors.object_color(obj.color_slot)
        };

        cmds.push(Draw2dCommand::Line {
            start: ground,
            end: p,
            color: SpatialDomeColors::draw2d(if is_selected {
                colors.selection_border
            } else {
                colors.drop_line
            }),
            width: if is_selected { 1.6 } else { 1.0 },
            opacity: if is_selected { 0.9 } else { 0.5 },
        });
        cmds.push(Draw2dCommand::Circle {
            center: ground,
            radius: 2.6,
            fill: SpatialDomeColors::draw2d(base_color.with_alpha(120)),
            stroke: SpatialDomeColors::draw2d(colors.border_subtle),
            stroke_width: 0.6,
            opacity: 0.7,
        });

        let halo_r = 9.0 + obj.spread.clamp(0.0, 1.0) * 16.0;
        cmds.push(Draw2dCommand::Circle {
            center: p,
            radius: halo_r,
            fill: SpatialDomeColors::draw2d(base_color.with_alpha(if is_selected {
                58
            } else {
                32
            })),
            stroke: SpatialDomeColors::draw2d(base_color.with_alpha(if is_selected {
                210
            } else {
                110
            })),
            stroke_width: if is_selected { 1.3 } else { 0.8 },
            opacity: 0.9,
        });

        cmds.push(Draw2dCommand::Circle {
            center: p,
            radius: if is_selected { 7.6 } else { 5.8 },
            fill: SpatialDomeColors::draw2d(base_color),
            stroke: SpatialDomeColors::draw2d(if is_selected {
                colors.selection_border
            } else {
                colors.text_on_accent
            }),
            stroke_width: if is_selected { 2.0 } else { 1.1 },
            opacity: if obj.muted { 0.55 } else { 1.0 },
        });

        if is_selected || ui_state.objects.len() <= 12 {
            cmds.push(Draw2dCommand::text(
                Rect::new(p.x - 18.0, p.y - 22.0, 48.0, 13.0),
                obj.name.clone(),
                9.2,
                SpatialDomeColors::draw2d(if is_selected {
                    colors.text_primary
                } else {
                    colors.text_secondary
                }),
            ));
        }
    }

    let drawn = cmds.len().saturating_sub(start_len);
    if drawn > MAX_OBJECTS_AND_DROPS_PRIMITIVES {
        cmds.truncate(start_len + MAX_OBJECTS_AND_DROPS_PRIMITIVES);
        MAX_OBJECTS_AND_DROPS_PRIMITIVES
    } else {
        drawn
    }
}

fn push_trajectories_and_timeline(
    ui_state: &SpatialDomeUiState,
    layout: &SpatialDomeLayoutMetrics,
    colors: &SpatialDomeColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();
    let plot = layout.dome_plot_rect;

    if ui_state.show_trajectories {
        for obj in ui_state.objects.iter().take(MAX_SPATIAL_OBJECTS) {
            if cmds.len().saturating_sub(start_len) + 4
                > MAX_TRAJECTORY_AND_TIMELINE_PRIMITIVES - 64
            {
                break;
            }
            if obj.trajectory.len() < 2 {
                continue;
            }
            let is_selected = ui_state.selected_object_id == Some(obj.id);
            let samples = if is_selected {
                TRAJECTORY_SAMPLES_SELECTED
            } else {
                TRAJECTORY_SAMPLES_UNSELECTED
            };
            let end_tick = ui_state.timeline_end_tick.max(1);
            let mut pts = Vec::with_capacity(samples + 1);
            for i in 0..=samples {
                let tick = (end_tick.saturating_mul(i as u64)) / (samples as u64);
                let (pos, _) = obj.sample_at_tick(tick);
                pts.push(project_dome_point(
                    plot,
                    ui_state.view_mode,
                    pos.azimuth_deg,
                    pos.elevation_deg,
                    pos.norm_radius(),
                ));
            }
            let color = if is_selected {
                colors.trajectory_primary
            } else {
                colors.object_color(obj.color_slot)
            };
            cmds.push(Draw2dCommand::Polyline {
                points: pts,
                color: SpatialDomeColors::draw2d(color),
                width: if is_selected { 2.0 } else { 1.1 },
                closed: false,
                opacity: if is_selected { 0.92 } else { 0.42 },
            });
        }
    }

    let tl = layout.timeline_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: tl,
        radii: [8.0; 4],
        fill: SpatialDomeColors::draw2d(colors.panel_bg),
        stroke: SpatialDomeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(tl.origin.x + 14.0, tl.origin.y + 10.0, 220.0, 16.0),
        COPY_TIMELINE_HEADING,
        11.5,
        SpatialDomeColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(tl.origin.x + 188.0, tl.origin.y + 11.0, 240.0, 14.0),
        COPY_TIMELINE_HINT,
        9.5,
        SpatialDomeColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.add_keyframe_btn_rect.origin.x - 102.0,
            tl.origin.y + 11.0,
            96.0,
            14.0,
        ),
        format_playhead_readout(ui_state.playhead_tick),
        9.5,
        SpatialDomeColors::draw2d(colors.lcd_digits),
    ));

    push_pill(
        layout.add_keyframe_btn_rect,
        COPY_BTN_ADD_KEYFRAME,
        false,
        colors,
        cmds,
    );
    push_pill(
        layout.remove_keyframe_btn_rect,
        COPY_BTN_REMOVE_KEYFRAME,
        false,
        colors,
        cmds,
    );

    let track = layout.timeline_track_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [6.0; 4],
        fill: SpatialDomeColors::draw2d(colors.ruler_bg),
        stroke: SpatialDomeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let ticks = 8usize;
    for i in 0..=ticks {
        let frac = (i as f32) / (ticks as f32);
        let x = track.origin.x + track.size.x * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, track.origin.y),
            end: Vec2::new(x, track.origin.y + track.size.y),
            color: SpatialDomeColors::draw2d(if i % 2 == 0 {
                colors.grid_major
            } else {
                colors.grid_minor
            }),
            width: 0.8,
            opacity: 0.55,
        });
        if i % 2 == 0 {
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    (x + 3.0).min(track.origin.x + track.size.x - 36.0),
                    track.origin.y + 3.0,
                    36.0,
                    12.0,
                ),
                format_bar_tick_label(i, ticks, ui_state.timeline_end_tick),
                8.5,
                SpatialDomeColors::draw2d(colors.ruler_text),
            ));
        }
    }

    if let Some(selected) = ui_state.selected_object() {
        let lane_az = track.origin.y + track.size.y * 0.48;
        let lane_el = track.origin.y + track.size.y * 0.78;
        let end_tick = ui_state.timeline_end_tick.max(1) as f64;
        let mut curve_pts = Vec::with_capacity(25);
        for i in 0..=24 {
            let norm = (i as f64) / 24.0;
            let tick = (norm * end_tick).round() as u64;
            let (pos, _) = selected.sample_at_tick(tick);
            let x = track.origin.x + track.size.x * (norm as f32);
            let y_norm = ((pos.azimuth_deg + 180.0) / 360.0).clamp(0.0, 1.0) as f32;
            let y = track.origin.y + 18.0 + (track.size.y - 26.0) * (1.0 - y_norm);
            curve_pts.push(Vec2::new(x, y));
        }
        cmds.push(Draw2dCommand::Polyline {
            points: curve_pts,
            color: SpatialDomeColors::draw2d(colors.trajectory_primary),
            width: 1.6,
            closed: false,
            opacity: 0.88,
        });
        for frame in selected.trajectory.iter().take(16) {
            let frac = (frame.tick as f64 / end_tick).clamp(0.0, 1.0) as f32;
            let kx = track.origin.x + track.size.x * frac;
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(kx, lane_az),
                radius: 4.0,
                fill: SpatialDomeColors::draw2d(colors.accent_primary),
                stroke: SpatialDomeColors::draw2d(colors.text_on_accent),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(kx, lane_el),
                radius: 3.0,
                fill: SpatialDomeColors::draw2d(
                    colors.elevation_tint(frame.position.elevation_deg),
                ),
                stroke: SpatialDomeColors::draw2d(colors.border_strong),
                stroke_width: 0.8,
                opacity: 0.9,
            });
        }
    }

    let play_norm = (ui_state.playhead_tick as f64 / ui_state.timeline_end_tick.max(1) as f64)
        .clamp(0.0, 1.0) as f32;
    let play_x = track.origin.x + track.size.x * play_norm;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(play_x, track.origin.y),
        end: Vec2::new(play_x, track.origin.y + track.size.y),
        color: SpatialDomeColors::draw2d(colors.playhead),
        width: 2.0,
        opacity: 1.0,
    });

    let drawn = cmds.len().saturating_sub(start_len);
    if drawn > MAX_TRAJECTORY_AND_TIMELINE_PRIMITIVES {
        cmds.truncate(start_len + MAX_TRAJECTORY_AND_TIMELINE_PRIMITIVES);
        MAX_TRAJECTORY_AND_TIMELINE_PRIMITIVES
    } else {
        drawn
    }
}

fn push_pill(
    rect: Rect,
    label: &str,
    active: bool,
    colors: &SpatialDomeColors,
    cmds: &mut Draw2dContext,
) {
    let fill = if active {
        colors.accent_primary
    } else {
        colors.card_bg
    };
    let stroke = if active {
        colors.selection_border
    } else {
        colors.border_subtle
    };
    let text_color = if active {
        colors.text_on_accent
    } else {
        colors.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: SpatialDomeColors::draw2d(fill),
        stroke: SpatialDomeColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + (rect.size.y - 14.0).max(2.0) * 0.5,
            (rect.size.x - 12.0).max(16.0),
            15.0,
        ),
        label,
        10.0,
        SpatialDomeColors::draw2d(text_color),
    ));
}

#[must_use]
fn slider_x_norm(slider: Rect, px: f32) -> f32 {
    ((px - slider.origin.x) / slider.size.x.max(1.0)).clamp(0.0, 1.0)
}

#[must_use]
fn dist_sq(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = ax - bx;
    let dy = ay - by;
    dx * dx + dy * dy
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
