use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::spatial_object_panner_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BTN_MUTE, COPY_BTN_UNMUTE, COPY_CARDINAL_BACK,
    COPY_CARDINAL_FLOOR, COPY_CARDINAL_FRONT, COPY_CARDINAL_LEFT, COPY_CARDINAL_RIGHT,
    COPY_CARDINAL_TOP, COPY_INTERLOCK_BYPASSED, COPY_INTERLOCK_NORMAL, COPY_LABEL_DISTANCE_MODE,
    COPY_LISTENER_LABEL, COPY_METER_HEADING, COPY_MONITOR_HEADING, COPY_MONITOR_OFF,
    COPY_MONITOR_ON, COPY_NO_SELECTION, COPY_OBJECT_HEADING, COPY_TELEMETRY_HEADING,
    COPY_TELEMETRY_OVER, COPY_TELEMETRY_SAFE, COPY_TELEMETRY_WARN, COPY_VIEW_SUBTITLE,
    COPY_VIEW_TITLE, bed_layout_label, binaural_mode_label, format_budget_readout,
    format_cartesian_readout, format_channel_budget, format_energy_readout, format_gain_linear,
    format_object_badge, format_spherical_readout, format_spread_percent, format_xrun_readout,
    view_mode_label,
};
use crate::views::spatial_object_panner_ui::state::{
    BinauralDistanceMode, Draw2dContext, Draw2dRect, MAX_ATMOS_TOTAL_CHANNELS,
    MAX_PRIMARY_SPHERE_PRIMITIVES, MAX_SIDEBAR_PANEL_PRIMITIVES, MAX_TOTAL_PANNER_PRIMITIVES,
    ObjectPannerViewMode, SpatialObjectPannerEvent, SpatialObjectPannerLayout,
    SpatialObjectPannerRenderStats, SpatialObjectPannerState, UnifiedBedLayout,
    cartesian_to_spherical_unit, normalize_zero,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const fn fnv1a_key(name: &str) -> u64 {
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

pub const KEY_SPATIAL_OBJECT_PANNER_ROOT: u64 = fnv1a_key("daw_spatial_object_panner_root");
pub const KEY_SPATIAL_OBJECT_PANNER_CANVAS: u64 = fnv1a_key("daw_spatial_object_panner_canvas");

const HIT_RADIUS_PX: f32 = 16.0;
const RING_SEGMENTS: usize = 24;

pub struct SpatialObjectPannerView;

impl SpatialObjectPannerView {
    #[must_use]
    pub fn render_for_theme(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme_id: DawThemeId,
        state: &SpatialObjectPannerState,
    ) -> SpatialObjectPannerRenderStats {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self::render_with_stats(ctx, rect, tokens, state)
    }

    pub fn render(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        tokens: &StudioThemeTokens,
        state: &SpatialObjectPannerState,
    ) -> usize {
        Self::render_with_stats(ctx, rect, tokens, state).total_primitives
    }

    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        tokens: &StudioThemeTokens,
        state: &SpatialObjectPannerState,
    ) -> SpatialObjectPannerRenderStats {
        let start_len = ctx.len();
        let layout = SpatialObjectPannerLayout::compute(rect);

        let sphere_start = ctx.len();
        push_root_and_header(state, &layout, tokens, ctx);
        push_sphere_canvas(state, &layout, tokens, ctx);
        let sphere_count = clamp_section_budget(ctx, sphere_start, MAX_PRIMARY_SPHERE_PRIMITIVES);

        let sidebar_start = ctx.len();
        push_sidebar_panels(state, &layout, tokens, ctx);
        let sidebar_count = clamp_section_budget(ctx, sidebar_start, MAX_SIDEBAR_PANEL_PRIMITIVES);

        let total_drawn = ctx.len().saturating_sub(start_len);
        let total = if total_drawn > MAX_TOTAL_PANNER_PRIMITIVES {
            ctx.truncate(start_len + MAX_TOTAL_PANNER_PRIMITIVES);
            MAX_TOTAL_PANNER_PRIMITIVES
        } else {
            total_drawn
        };

        SpatialObjectPannerRenderStats {
            primary_sphere_primitives: sphere_count,
            sidebar_panel_primitives: sidebar_count,
            total_primitives: total,
        }
    }

    pub fn handle_pointer_event(
        rect: Draw2dRect,
        pointer_pos: [f32; 2],
        pressed: bool,
        released: bool,
        state: &mut SpatialObjectPannerState,
    ) -> Vec<SpatialObjectPannerEvent> {
        let mut events = Vec::new();
        let px = pointer_pos[0];
        let py = pointer_pos[1];
        if !px.is_finite() || !py.is_finite() {
            return events;
        }

        let layout = SpatialObjectPannerLayout::compute(rect);

        if released {
            state.dragging_object_id = None;
            return events;
        }

        if !pressed {
            if let Some(drag_id) = state.dragging_object_id
                && let Some(obj) = state.objects.get(&drag_id)
            {
                let (x, y, z) = unproject_point(
                    layout.sphere_plot_rect,
                    state.view_mode,
                    px,
                    py,
                    obj.x,
                    obj.y,
                    obj.z,
                );
                events.push(SpatialObjectPannerEvent::DragObjectPosition {
                    object_id: drag_id,
                    x,
                    y,
                    z,
                });
            }
            return events;
        }

        for (idx, mode) in ObjectPannerViewMode::ALL.iter().copied().enumerate() {
            if rect_contains(layout.view_btn_rects[idx], px, py) {
                events.push(SpatialObjectPannerEvent::SelectViewMode(mode));
                return events;
            }
        }

        for (idx, bed) in UnifiedBedLayout::ALL.iter().copied().enumerate() {
            if rect_contains(layout.layout_btn_rects[idx], px, py) {
                events.push(SpatialObjectPannerEvent::SelectLayout(bed));
                return events;
            }
        }

        if rect_contains(layout.monitor_toggle_rect, px, py) {
            events.push(SpatialObjectPannerEvent::ToggleBinauralMonitor);
            return events;
        }

        if let Some(sel_id) = state.selected_object_id {
            if rect_contains(layout.mute_btn_rect, px, py) {
                events.push(SpatialObjectPannerEvent::ToggleMute(sel_id));
                return events;
            }
            for (idx, mode) in BinauralDistanceMode::ALL.iter().copied().enumerate() {
                if rect_contains(layout.binaural_btn_rects[idx], px, py) {
                    events.push(SpatialObjectPannerEvent::SelectBinauralMode {
                        object_id: sel_id,
                        mode,
                    });
                    return events;
                }
            }
        }

        if rect_contains(layout.sphere_plot_rect, px, py) {
            let mut best: Option<(u32, f32)> = None;
            for obj in state.objects.values() {
                let pt = project_point(
                    layout.sphere_plot_rect,
                    state.view_mode,
                    obj.x,
                    obj.y,
                    obj.z,
                );
                let dx = pt.x - px;
                let dy = pt.y - py;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist <= HIT_RADIUS_PX {
                    let replace = match best {
                        Some((_, prev_dist)) => dist < prev_dist,
                        None => true,
                    };
                    if replace {
                        best = Some((obj.object_id, dist));
                    }
                }
            }
            if let Some((hit_id, _)) = best {
                state.selected_object_id = Some(hit_id);
                state.dragging_object_id = Some(hit_id);
                events.push(SpatialObjectPannerEvent::SelectObject(hit_id));
                return events;
            }
            if let Some(sel_id) = state.selected_object_id
                && let Some(obj) = state.objects.get(&sel_id)
            {
                let (x, y, z) = unproject_point(
                    layout.sphere_plot_rect,
                    state.view_mode,
                    px,
                    py,
                    obj.x,
                    obj.y,
                    obj.z,
                );
                state.dragging_object_id = Some(sel_id);
                events.push(SpatialObjectPannerEvent::DragObjectPosition {
                    object_id: sel_id,
                    x,
                    y,
                    z,
                });
            }
        }

        events
    }
}

pub fn build_spatial_object_panner_view(
    theme_id: DawThemeId,
    state: &SpatialObjectPannerState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> SpatialObjectPannerRenderStats {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let rect = Rect::new(0.0, 0.0, width_px.max(760.0), height_px.max(480.0));
    let mut cmds = Vec::with_capacity(512);
    let stats = SpatialObjectPannerView::render_with_stats(&mut cmds, rect, tokens, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(tokens.surface.canvas.to_rgba_array());

    view.container(KEY_SPATIAL_OBJECT_PANNER_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SPATIAL_OBJECT_PANNER_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_SPATIAL_OBJECT_PANNER_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(
            KEY_SPATIAL_OBJECT_PANNER_CANVAS,
            Role::Group,
            COPY_ACC_CANVAS,
        );
    });

    stats
}

fn clamp_section_budget(cmds: &mut Draw2dContext, start: usize, max_items: usize) -> usize {
    let drawn = cmds.len().saturating_sub(start);
    if drawn > max_items {
        cmds.truncate(start + max_items);
        max_items
    } else {
        drawn
    }
}

fn transparent_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn rect_contains(rect: Draw2dRect, px: f32, py: f32) -> bool {
    px >= rect.origin.x
        && px <= rect.origin.x + rect.size.x
        && py >= rect.origin.y
        && py <= rect.origin.y + rect.size.y
}

fn sphere_origin_and_radius(plot_rect: Draw2dRect) -> (Vec2, f32) {
    let cx = plot_rect.origin.x + plot_rect.size.x * 0.5;
    let cy = plot_rect.origin.y + plot_rect.size.y * 0.5;
    let radius = (plot_rect.size.x.min(plot_rect.size.y) * 0.42).max(60.0);
    (Vec2::new(cx, cy), radius)
}

fn project_point(
    plot_rect: Draw2dRect,
    mode: ObjectPannerViewMode,
    x: f64,
    y: f64,
    z: f64,
) -> Vec2 {
    let (origin, radius) = sphere_origin_and_radius(plot_rect);
    let sx = if x.is_finite() {
        x.clamp(-1.0, 1.0)
    } else {
        0.0
    } as f32;
    let sy = if y.is_finite() {
        y.clamp(-1.0, 1.0)
    } else {
        0.0
    } as f32;
    let sz = if z.is_finite() {
        z.clamp(0.0, 1.0)
    } else {
        0.0
    } as f32;

    match mode {
        ObjectPannerViewMode::TopDown => Vec2::new(origin.x + sx * radius, origin.y - sy * radius),
        ObjectPannerViewMode::Front => Vec2::new(
            origin.x + sx * radius,
            origin.y + radius * 0.45 - sz * radius * 1.15,
        ),
        ObjectPannerViewMode::Side => Vec2::new(
            origin.x + sy * radius,
            origin.y + radius * 0.45 - sz * radius * 1.15,
        ),
    }
}

fn unproject_point(
    plot_rect: Draw2dRect,
    mode: ObjectPannerViewMode,
    px: f32,
    py: f32,
    current_x: f64,
    current_y: f64,
    current_z: f64,
) -> (f64, f64, f64) {
    let (origin, radius) = sphere_origin_and_radius(plot_rect);
    let nx = f64::from((px - origin.x) / radius).clamp(-1.0, 1.0);
    let ny = f64::from((origin.y - py) / radius).clamp(-1.0, 1.0);
    match mode {
        ObjectPannerViewMode::TopDown => (normalize_zero(nx), normalize_zero(ny), current_z),
        ObjectPannerViewMode::Front => {
            let nz = f64::from((origin.y + radius * 0.45 - py) / (radius * 1.15)).clamp(0.0, 1.0);
            (normalize_zero(nx), current_y, normalize_zero(nz))
        }
        ObjectPannerViewMode::Side => {
            let nz = f64::from((origin.y + radius * 0.45 - py) / (radius * 1.15)).clamp(0.0, 1.0);
            (current_x, normalize_zero(nx), normalize_zero(nz))
        }
    }
}

fn push_pill(
    rect: Draw2dRect,
    label: &str,
    active: bool,
    tokens: &StudioThemeTokens,
    cmds: &mut Draw2dContext,
) {
    let fill = if active {
        tokens.accent.selection_fill.to_draw2d()
    } else {
        tokens.surface.card.to_draw2d()
    };
    let stroke = if active {
        tokens.accent.selection_border.to_draw2d()
    } else {
        tokens.border.subtle.to_draw2d()
    };
    let text_color = if active {
        tokens.text.primary.to_draw2d()
    } else {
        tokens.text.secondary.to_draw2d()
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill,
        stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 5.0,
            (rect.size.x - 12.0).max(8.0),
            14.0,
        ),
        label,
        10.0,
        text_color,
    ));
}

fn push_root_and_header(
    state: &SpatialObjectPannerState,
    layout: &SpatialObjectPannerLayout,
    tokens: &StudioThemeTokens,
    cmds: &mut Draw2dContext,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [10.0; 4],
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 9.0,
            260.0,
            18.0,
        ),
        COPY_VIEW_TITLE,
        14.0,
        tokens.text.primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 30.0,
            260.0,
            14.0,
        ),
        COPY_VIEW_SUBTITLE,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let budget_text = format_channel_budget(
        state.layout.channel_count(),
        state.objects.len(),
        MAX_ATMOS_TOTAL_CHANNELS,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 280.0,
            layout.header_rect.origin.y + 20.0,
            240.0,
            16.0,
        ),
        &budget_text,
        10.5,
        tokens.lcd.primary_digits.to_draw2d(),
    ));

    for (idx, mode) in ObjectPannerViewMode::ALL.iter().copied().enumerate() {
        push_pill(
            layout.view_btn_rects[idx],
            view_mode_label(mode),
            state.view_mode == mode,
            tokens,
            cmds,
        );
    }
}

fn push_sphere_canvas(
    state: &SpatialObjectPannerState,
    layout: &SpatialObjectPannerLayout,
    tokens: &StudioThemeTokens,
    cmds: &mut Draw2dContext,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.sphere_panel_rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (idx, bed) in UnifiedBedLayout::ALL.iter().copied().enumerate() {
        push_pill(
            layout.layout_btn_rects[idx],
            bed_layout_label(bed),
            state.layout == bed,
            tokens,
            cmds,
        );
    }

    let (origin, radius) = sphere_origin_and_radius(layout.sphere_plot_rect);

    match state.view_mode {
        ObjectPannerViewMode::TopDown => {
            for ring in [0.33_f32, 0.66_f32, 1.0_f32] {
                let mut pts = Vec::with_capacity(RING_SEGMENTS);
                for seg in 0..RING_SEGMENTS {
                    let angle = (seg as f32 / RING_SEGMENTS as f32) * std::f32::consts::TAU;
                    pts.push(Vec2::new(
                        origin.x + angle.cos() * radius * ring,
                        origin.y + angle.sin() * radius * ring,
                    ));
                }
                let major = ring > 0.9;
                cmds.push(Draw2dCommand::Polyline {
                    points: pts,
                    color: if major {
                        tokens.border.strong.to_draw2d()
                    } else {
                        tokens.timeline.grid_beat.to_draw2d()
                    },
                    width: if major { 1.4 } else { 0.9 },
                    closed: true,
                    opacity: if major { 0.95 } else { 0.65 },
                });
            }
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(origin.x - radius, origin.y),
                end: Vec2::new(origin.x + radius, origin.y),
                color: tokens.timeline.grid_bar.to_draw2d(),
                width: 1.0,
                opacity: 0.7,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(origin.x, origin.y - radius),
                end: Vec2::new(origin.x, origin.y + radius),
                color: tokens.timeline.grid_bar.to_draw2d(),
                width: 1.0,
                opacity: 0.7,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(origin.x - 10.0, origin.y - radius - 16.0, 20.0, 14.0),
                COPY_CARDINAL_FRONT,
                9.5,
                tokens.text.secondary.to_draw2d(),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(origin.x - 10.0, origin.y + radius + 4.0, 20.0, 14.0),
                COPY_CARDINAL_BACK,
                9.5,
                tokens.text.secondary.to_draw2d(),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(origin.x - radius - 22.0, origin.y - 7.0, 18.0, 14.0),
                COPY_CARDINAL_LEFT,
                9.5,
                tokens.text.secondary.to_draw2d(),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(origin.x + radius + 6.0, origin.y - 7.0, 18.0, 14.0),
                COPY_CARDINAL_RIGHT,
                9.5,
                tokens.text.secondary.to_draw2d(),
            ));
        }
        ObjectPannerViewMode::Front | ObjectPannerViewMode::Side => {
            let base_y = origin.y + radius * 0.45;
            let mut dome = Vec::with_capacity(RING_SEGMENTS + 1);
            for seg in 0..=RING_SEGMENTS {
                let angle = (seg as f32 / RING_SEGMENTS as f32) * std::f32::consts::PI;
                dome.push(Vec2::new(
                    origin.x - angle.cos() * radius,
                    base_y - angle.sin() * radius * 1.15,
                ));
            }
            cmds.push(Draw2dCommand::Polyline {
                points: dome,
                color: tokens.border.strong.to_draw2d(),
                width: 1.4,
                closed: false,
                opacity: 0.95,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(origin.x - radius, base_y),
                end: Vec2::new(origin.x + radius, base_y),
                color: tokens.border.strong.to_draw2d(),
                width: 1.2,
                opacity: 0.85,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(origin.x, base_y),
                end: Vec2::new(origin.x, base_y - radius * 1.15),
                color: tokens.timeline.grid_bar.to_draw2d(),
                width: 1.0,
                opacity: 0.65,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(origin.x - 10.0, base_y - radius * 1.15 - 16.0, 20.0, 14.0),
                COPY_CARDINAL_TOP,
                9.5,
                tokens.text.secondary.to_draw2d(),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(origin.x - 10.0, base_y + 4.0, 20.0, 14.0),
                COPY_CARDINAL_FLOOR,
                9.5,
                tokens.text.secondary.to_draw2d(),
            ));
        }
    }

    for anchor in state.layout.speaker_anchors() {
        let p = project_point(
            layout.sphere_plot_rect,
            state.view_mode,
            anchor.x,
            anchor.y,
            anchor.z,
        );
        let fill = if anchor.is_lfe {
            tokens.status.warning.with_alpha(180).to_draw2d()
        } else {
            tokens.waveform.envelope_node.with_alpha(170).to_draw2d()
        };
        cmds.push(Draw2dCommand::Circle {
            center: p,
            radius: if anchor.is_lfe { 5.2 } else { 4.5 },
            fill,
            stroke: tokens.border.strong.to_draw2d(),
            stroke_width: 1.0,
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(p.x - 18.0, p.y - 16.0, 36.0, 12.0),
            anchor.label,
            8.5,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let listener = project_point(layout.sphere_plot_rect, state.view_mode, 0.0, 0.0, 0.0);
    cmds.push(Draw2dCommand::Circle {
        center: listener,
        radius: 6.5,
        fill: tokens.accent.primary.to_draw2d(),
        stroke: tokens.text.on_accent.to_draw2d(),
        stroke_width: 1.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(listener.x - 18.0, listener.y + 8.0, 36.0, 12.0),
        COPY_LISTENER_LABEL,
        8.5,
        tokens.text.primary.to_draw2d(),
    ));

    for obj in state.objects.values() {
        let is_selected = state.selected_object_id == Some(obj.object_id);
        let p = project_point(
            layout.sphere_plot_rect,
            state.view_mode,
            obj.x,
            obj.y,
            obj.z,
        );
        let swatch = tokens.track_swatch(obj.color_slot).accent_bar;
        let base_color = if obj.muted {
            tokens.text.disabled
        } else {
            swatch
        };
        if state.view_mode != ObjectPannerViewMode::TopDown {
            let floor_p =
                project_point(layout.sphere_plot_rect, state.view_mode, obj.x, obj.y, 0.0);
            cmds.push(Draw2dCommand::Line {
                start: floor_p,
                end: p,
                color: tokens.border.strong.to_draw2d(),
                width: 1.0,
                opacity: 0.6,
            });
        }
        let halo_r = 9.0 + (obj.spread.clamp(0.0, 1.0) as f32) * 16.0;
        cmds.push(Draw2dCommand::Circle {
            center: p,
            radius: halo_r,
            fill: transparent_color(),
            stroke: base_color
                .with_alpha(if is_selected { 215 } else { 115 })
                .to_draw2d(),
            stroke_width: if is_selected { 1.4 } else { 0.8 },
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::Circle {
            center: p,
            radius: if is_selected { 7.4 } else { 5.6 },
            fill: base_color.to_draw2d(),
            stroke: if is_selected {
                tokens.accent.selection_border.to_draw2d()
            } else {
                tokens.text.on_accent.to_draw2d()
            },
            stroke_width: if is_selected { 2.0 } else { 1.0 },
            opacity: 1.0,
        });
        let label = format_object_badge(obj.object_id, obj.muted);
        cmds.push(Draw2dCommand::text(
            Rect::new(p.x + 10.0, p.y - 7.0, 68.0, 14.0),
            &label,
            9.0,
            tokens.text.primary.to_draw2d(),
        ));
    }
}

fn push_sidebar_panels(
    state: &SpatialObjectPannerState,
    layout: &SpatialObjectPannerLayout,
    tokens: &StudioThemeTokens,
    cmds: &mut Draw2dContext,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.sidebar_rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.monitor_card_rect,
        radii: [6.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.monitor_card_rect.origin.x + 10.0,
            layout.monitor_card_rect.origin.y + 8.0,
            layout.monitor_card_rect.size.x - 20.0,
            16.0,
        ),
        COPY_MONITOR_HEADING,
        10.5,
        tokens.text.primary.to_draw2d(),
    ));
    let monitor_label = if state.binaural_monitor_enabled {
        COPY_MONITOR_ON
    } else {
        COPY_MONITOR_OFF
    };
    push_pill(
        layout.monitor_toggle_rect,
        monitor_label,
        state.binaural_monitor_enabled,
        tokens,
        cmds,
    );
    let interlock_label = if state.crossfeed_auto_bypassed {
        COPY_INTERLOCK_BYPASSED
    } else {
        COPY_INTERLOCK_NORMAL
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.monitor_card_rect.origin.x + 10.0,
            layout.monitor_card_rect.origin.y + 57.0,
            layout.monitor_card_rect.size.x - 20.0,
            12.0,
        ),
        interlock_label,
        8.5,
        if state.crossfeed_auto_bypassed {
            tokens.status.success.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        },
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.inspector_card_rect,
        radii: [6.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.inspector_card_rect.origin.x + 10.0,
            layout.inspector_card_rect.origin.y + 10.0,
            120.0,
            16.0,
        ),
        COPY_OBJECT_HEADING,
        10.5,
        tokens.text.primary.to_draw2d(),
    ));

    if let Some(obj) = state.selected_object() {
        push_pill(
            layout.mute_btn_rect,
            if obj.muted {
                COPY_BTN_UNMUTE
            } else {
                COPY_BTN_MUTE
            },
            obj.muted,
            tokens,
            cmds,
        );
        let cart_text = format_cartesian_readout(obj.x, obj.y, obj.z);
        let (az, el, rad) = cartesian_to_spherical_unit(obj.x, obj.y, obj.z);
        let sph_text = format_spherical_readout(az, el, rad);
        let spread_text = format_spread_percent(obj.spread);
        let gain_text = format_gain_linear(obj.gain_linear);

        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.inspector_card_rect.origin.x + 10.0,
                layout.inspector_card_rect.origin.y + 34.0,
                layout.inspector_card_rect.size.x - 20.0,
                14.0,
            ),
            &cart_text,
            9.5,
            tokens.lcd.primary_digits.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.inspector_card_rect.origin.x + 10.0,
                layout.inspector_card_rect.origin.y + 52.0,
                layout.inspector_card_rect.size.x - 20.0,
                14.0,
            ),
            &sph_text,
            9.5,
            tokens.text.secondary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.inspector_card_rect.origin.x + 10.0,
                layout.inspector_card_rect.origin.y + 72.0,
                layout.inspector_card_rect.size.x - 20.0,
                14.0,
            ),
            &spread_text,
            9.5,
            tokens.text.primary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.inspector_card_rect.origin.x + 110.0,
                layout.inspector_card_rect.origin.y + 72.0,
                120.0,
                14.0,
            ),
            &gain_text,
            9.5,
            tokens.text.primary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.inspector_card_rect.origin.x + 10.0,
                layout.inspector_card_rect.origin.y + 94.0,
                layout.inspector_card_rect.size.x - 20.0,
                14.0,
            ),
            COPY_LABEL_DISTANCE_MODE,
            9.0,
            tokens.text.secondary.to_draw2d(),
        ));
        for (idx, mode) in BinauralDistanceMode::ALL.iter().copied().enumerate() {
            push_pill(
                layout.binaural_btn_rects[idx],
                binaural_mode_label(mode),
                obj.binaural_mode == mode,
                tokens,
                cmds,
            );
        }
    } else {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.inspector_card_rect.origin.x + 10.0,
                layout.inspector_card_rect.origin.y + 44.0,
                layout.inspector_card_rect.size.x - 20.0,
                16.0,
            ),
            COPY_NO_SELECTION,
            10.0,
            tokens.text.disabled.to_draw2d(),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.telemetry_card_rect,
        radii: [6.0; 4],
        fill: tokens.lcd.background.to_draw2d(),
        stroke: tokens.lcd.border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.telemetry_card_rect.origin.x + 10.0,
            layout.telemetry_card_rect.origin.y + 8.0,
            layout.telemetry_card_rect.size.x - 20.0,
            14.0,
        ),
        COPY_TELEMETRY_HEADING,
        10.0,
        tokens.text.primary.to_draw2d(),
    ));
    let budget_line = format_budget_readout(
        state.telemetry.rt_block_micros,
        state.telemetry.budget_micros,
    );
    let energy_line = format_energy_readout(
        state.telemetry.total_hoa_energy,
        state.telemetry.total_speaker_energy,
    );
    let status_text = if state.telemetry.is_over_budget() {
        COPY_TELEMETRY_OVER
    } else if state.telemetry.is_near_degrade() {
        COPY_TELEMETRY_WARN
    } else {
        COPY_TELEMETRY_SAFE
    };
    let status_color = if state.telemetry.is_over_budget() {
        tokens.status.error.to_draw2d()
    } else if state.telemetry.is_near_degrade() {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.telemetry_card_rect.origin.x + 10.0,
            layout.telemetry_card_rect.origin.y + 26.0,
            layout.telemetry_card_rect.size.x - 20.0,
            13.0,
        ),
        &budget_line,
        9.0,
        tokens.lcd.primary_digits.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.telemetry_card_rect.origin.x + 10.0,
            layout.telemetry_card_rect.origin.y + 42.0,
            layout.telemetry_card_rect.size.x - 20.0,
            13.0,
        ),
        &energy_line,
        9.0,
        tokens.text.secondary.to_draw2d(),
    ));
    let xrun_text = format_xrun_readout(state.telemetry.xrun_count);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.telemetry_card_rect.origin.x + 10.0,
            layout.telemetry_card_rect.origin.y + 58.0,
            150.0,
            13.0,
        ),
        status_text,
        9.0,
        status_color,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.telemetry_card_rect.origin.x + layout.telemetry_card_rect.size.x - 76.0,
            layout.telemetry_card_rect.origin.y + 58.0,
            66.0,
            13.0,
        ),
        &xrun_text,
        9.0,
        if state.telemetry.xrun_count == 0 {
            tokens.status.success.to_draw2d()
        } else {
            tokens.status.error.to_draw2d()
        },
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.meters_card_rect,
        radii: [6.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.meters_card_rect.origin.x + 10.0,
            layout.meters_card_rect.origin.y + 6.0,
            layout.meters_card_rect.size.x - 20.0,
            14.0,
        ),
        COPY_METER_HEADING,
        9.5,
        tokens.text.primary.to_draw2d(),
    ));

    let ch_count = state.layout.channel_count();
    let bar_area_x = layout.meters_card_rect.origin.x + 10.0;
    let bar_area_y = layout.meters_card_rect.origin.y + 24.0;
    let bar_area_w = (layout.meters_card_rect.size.x - 20.0).max(80.0);
    let bar_area_h = (layout.meters_card_rect.size.y - 34.0).max(20.0);
    let gap = 3.0;
    let bar_w = ((bar_area_w - gap * (ch_count.saturating_sub(1) as f32)) / ch_count.max(1) as f32)
        .max(4.0);

    for ch in 0..ch_count {
        let rms = state.telemetry.speaker_rms[ch];
        let level = if rms.is_finite() {
            rms.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let bx = bar_area_x + (ch as f32) * (bar_w + gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, bar_area_y, bar_w, bar_area_h),
            radii: [2.0; 4],
            fill: tokens.surface.canvas.to_draw2d(),
            stroke: transparent_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let fill_h = bar_area_h * level;
        if fill_h > 0.5 {
            let meter_color = if level > 0.9 {
                tokens.status.error.to_draw2d()
            } else if level > 0.7 {
                tokens.status.warning.to_draw2d()
            } else {
                tokens.accent.primary.to_draw2d()
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(bx, bar_area_y + (bar_area_h - fill_h), bar_w, fill_h),
                radii: [2.0; 4],
                fill: meter_color,
                stroke: transparent_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }
}
