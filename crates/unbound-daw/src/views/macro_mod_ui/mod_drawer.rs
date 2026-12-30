use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::design_system::{
    CanvasSemanticPalette, ElevationCard, RadiusScale, SpacingScale, TypographyRole, text_style,
    truncate_with_ellipsis,
};

use crate::views::macro_mod_ui::copy::{
    COPY_ACC_MOD_DRAWER, COPY_ACC_SOURCE_WAVEFORM_CANVAS, COPY_BADGE_NO_ROUTES, COPY_BTN_ADD_ROUTE,
    COPY_BTN_DEPTH_MINUS, COPY_BTN_DEPTH_PLUS, COPY_BTN_REMOVE_ROUTE, COPY_BTN_ROUTE_BYPASSED,
    COPY_BTN_ROUTE_ENABLED, COPY_LABEL_CURVE, COPY_LABEL_DEPTH, COPY_LABEL_POLARITY,
    COPY_SECTION_MOD_DRAWER, COPY_SECTION_MOD_ROUTES, COPY_SECTION_MOD_SOURCES,
    format_percent_signed, format_route_count, format_source_rate_hz, format_via_source_label,
};
use crate::views::macro_mod_ui::state::MacroModWorkspaceState;
use crate::views::macro_mod_ui::types::{
    MacroModAction, MacroModPalette, MacroModViewportMetrics, ModSourceKind, ModSourcePreviewItem,
    macro_mod_key,
};
use crate::views::studio_theme::preset::StudioThemeId;

pub const KEY_MOD_DRAWER_ROOT: u64 = macro_mod_key("daw_macro_mod_drawer_root");
pub const KEY_MOD_SOURCE_WAVEFORM_CANVAS: u64 = macro_mod_key("daw_macro_mod_source_waveform");

pub fn build_mod_source_waveform_draw_commands(
    source: &ModSourcePreviewItem,
    theme_id: StudioThemeId,
    canvas_size: Vec2,
) -> Vec<Draw2dCommand> {
    let palette = MacroModPalette::for_theme(theme_id);
    let w = canvas_size.x.max(120.0);
    let h = canvas_size.y.max(48.0);
    let pad_x = 8.0_f32;
    let pad_y = 8.0_f32;
    let plot_w = (w - pad_x * 2.0).max(20.0);
    let plot_h = (h - pad_y * 2.0).max(20.0);
    let mid_y = pad_y + plot_h * 0.5;

    let mut cmds = Vec::with_capacity(10);

    let border_pts = vec![
        Vec2::new(1.0, 1.0),
        Vec2::new(w - 1.0, 1.0),
        Vec2::new(w - 1.0, h - 1.0),
        Vec2::new(1.0, h - 1.0),
    ];
    cmds.push(Draw2dCommand::Polyline {
        points: border_pts,
        color: MacroModPalette::to_draw2d(palette.waveform_grid),
        width: 1.0,
        closed: true,
        opacity: 0.85,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(pad_x, mid_y),
        end: Vec2::new(pad_x + plot_w, mid_y),
        color: MacroModPalette::to_draw2d(palette.waveform_grid),
        width: 1.0,
        opacity: 0.6,
    });

    for quarter in [0.25_f32, 0.5, 0.75] {
        let gx = pad_x + plot_w * quarter;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, pad_y),
            end: Vec2::new(gx, pad_y + plot_h),
            color: MacroModPalette::to_draw2d(palette.waveform_grid),
            width: 1.0,
            opacity: 0.35,
        });
    }

    let samples = source.sample_waveform(64);
    let mut wave_pts = Vec::with_capacity(samples.len());
    let denom = (samples.len().saturating_sub(1)).max(1) as f32;
    for (idx, sample) in samples.iter().enumerate() {
        let x = pad_x + (idx as f32 / denom) * plot_w;
        let y = mid_y - sample.clamp(-1.0, 1.0) * (plot_h * 0.44);
        wave_pts.push(Vec2::new(x, y));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: wave_pts,
        color: MacroModPalette::to_draw2d(palette.waveform_line),
        width: 2.0,
        closed: false,
        opacity: 1.0,
    });

    let phase = if source.phase_norm.is_finite() {
        source.phase_norm.clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let head_x = pad_x + phase * plot_w;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(head_x, pad_y),
        end: Vec2::new(head_x, pad_y + plot_h),
        color: MacroModPalette::to_draw2d(palette.waveform_playhead),
        width: 2.0,
        opacity: 0.85,
    });

    let live_y = mid_y - (source.live_value.clamp(-1.0, 1.0) as f32) * (plot_h * 0.44);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(head_x, live_y),
        radius: RadiusScale::Control.px(),
        fill: MacroModPalette::to_draw2d(palette.mod_live_dot),
        stroke: MacroModPalette::to_draw2d(palette.waveform_playhead),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds
}

pub fn build_depth_slider_draw_commands(
    depth: f64,
    enabled: bool,
    theme_id: StudioThemeId,
    canvas_size: Vec2,
) -> Vec<Draw2dCommand> {
    let palette = MacroModPalette::for_theme(theme_id);
    let w = canvas_size.x.max(64.0);
    let h = canvas_size.y.max(18.0);
    let mid_x = w * 0.5;
    let mid_y = h * 0.5;
    let pad_x = 6.0_f32;
    let track_half = (w * 0.5 - pad_x).max(16.0);
    let clamped = if depth.is_finite() {
        depth.clamp(-1.0, 1.0) as f32
    } else {
        0.0
    };
    let thumb_x = mid_x + clamped * track_half;
    let fill_color = if clamped >= 0.0 {
        MacroModPalette::to_draw2d(palette.depth_positive)
    } else {
        MacroModPalette::to_draw2d(palette.depth_negative)
    };
    let opacity = if enabled { 1.0 } else { 0.4 };

    vec![
        Draw2dCommand::Line {
            start: Vec2::new(pad_x, mid_y),
            end: Vec2::new(w - pad_x, mid_y),
            color: MacroModPalette::to_draw2d(palette.waveform_grid),
            width: 4.0,
            opacity: 0.75,
        },
        Draw2dCommand::Line {
            start: Vec2::new(mid_x, 3.0),
            end: Vec2::new(mid_x, h - 3.0),
            color: MacroModPalette::to_draw2d(palette.waveform_grid),
            width: 1.0,
            opacity: 0.9,
        },
        Draw2dCommand::Line {
            start: Vec2::new(mid_x, mid_y),
            end: Vec2::new(thumb_x, mid_y),
            color: fill_color,
            width: 4.0,
            opacity,
        },
        Draw2dCommand::Circle {
            center: Vec2::new(thumb_x, mid_y),
            radius: RadiusScale::Control.px(),
            fill: MacroModPalette::to_draw2d(palette.mod_live_dot),
            stroke: fill_color,
            stroke_width: 2.0,
            opacity,
        },
        Draw2dCommand::Circle {
            center: Vec2::new(mid_x, mid_y),
            radius: RadiusScale::Micro.px(),
            fill: CanvasSemanticPalette::transparent(),
            stroke: MacroModPalette::to_draw2d(palette.waveform_grid),
            stroke_width: 1.0,
            opacity: 0.6,
        },
    ]
}

pub fn build_mod_matrix_drawer(
    state: &MacroModWorkspaceState,
    metrics: MacroModViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    if !state.drawer_open {
        return;
    }

    let drawer_card = ElevationCard::raised()
        .with_width(Dim::percent(100.0))
        .with_spacing(SpacingScale::Card)
        .with_radius(RadiusScale::Card);

    drawer_card.build(KEY_MOD_DRAWER_ROOT, view, |drawer| {
        let active_routes = state.routes.iter().filter(|r| r.enabled).count();
        let hdr_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Card.gap_px());
        drawer.container(macro_mod_key("daw_mod_drawer_header"), hdr_desc, |hdr| {
            hdr.text(
                macro_mod_key("daw_mod_drawer_title"),
                COPY_SECTION_MOD_DRAWER,
                text_style(TypographyRole::SectionTitle),
            );
            hdr.badge(
                macro_mod_key("daw_mod_drawer_route_count"),
                BadgeDesc::label(format_route_count(active_routes, state.routes.len())),
            );
            if let Some(target) = state.targets.first() {
                let add_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_ADD_ROUTE)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_BTN_ADD_ROUTE);
                hdr.button_action(
                    macro_mod_key("daw_mod_drawer_add_route"),
                    add_btn,
                    MacroModAction::AddModRoute {
                        source_id: state.selected_source_id,
                        target_widget_id: target.widget_id,
                    },
                );
            }
        });

        drawer.divider(macro_mod_key("daw_mod_drawer_div"), DividerDesc::rule());

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(if metrics.compact { 8.0 } else { 12.0 });
        drawer.container(macro_mod_key("daw_mod_drawer_body"), body_desc, |body| {
            build_source_preview_column(state, metrics, body);
            build_route_list_column(state, metrics, body);
        });

        drawer.declare_semantic(KEY_MOD_DRAWER_ROOT, Role::Group, COPY_ACC_MOD_DRAWER);
    });
}

fn build_source_preview_column(
    state: &MacroModWorkspaceState,
    metrics: MacroModViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let col_w = metrics.waveform_canvas_size.x + 20.0;
    let col_card = ElevationCard::sunken()
        .with_width(Dim::px(col_w))
        .with_spacing(SpacingScale::Standard)
        .with_radius(RadiusScale::Control);

    col_card.build(macro_mod_key("daw_mod_sources_col"), view, |col| {
        col.text(
            macro_mod_key("daw_mod_sources_title"),
            COPY_SECTION_MOD_SOURCES,
            text_style(TypographyRole::Body),
        );

        let list_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Compact.gap_px());
        col.container(macro_mod_key("daw_mod_sources_list"), list_desc, |list| {
            for source in &state.sources {
                let selected = source.source_id == state.selected_source_id;
                let label = format!("{} · {}", source.name, source.kind.label());
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact();
                list.button_action(
                    macro_mod_key("daw_mod_source_btn") ^ source.source_id,
                    btn,
                    MacroModAction::SelectModSource(source.source_id),
                );
            }
        });

        if let Some(active_source) = state.selected_source() {
            let cmds = build_mod_source_waveform_draw_commands(
                active_source,
                state.theme_id,
                metrics.waveform_canvas_size,
            );
            col.canvas_draw_list(
                KEY_MOD_SOURCE_WAVEFORM_CANVAS,
                Some(metrics.waveform_canvas_size),
                cmds,
            );
            col.declare_semantic(
                KEY_MOD_SOURCE_WAVEFORM_CANVAS,
                Role::Group,
                COPY_ACC_SOURCE_WAVEFORM_CANVAS,
            );

            let meta_row = RawNodeDesc::container().row().gap(6.0);
            col.container(macro_mod_key("daw_mod_source_meta"), meta_row, |meta| {
                meta.badge(
                    macro_mod_key("daw_mod_source_kind_badge"),
                    BadgeDesc::label(active_source.kind.label()),
                );
                meta.badge(
                    macro_mod_key("daw_mod_source_rate_badge"),
                    BadgeDesc::label(format_source_rate_hz(active_source.rate_hz)),
                );
                if active_source.kind == ModSourceKind::Lfo {
                    let wave_btn = ButtonDesc::new(Rect::ZERO, active_source.wave_shape.label())
                        .with_variant(ButtonVariant::Subtle)
                        .compact();
                    meta.button_action(
                        macro_mod_key("daw_mod_source_wave_btn"),
                        wave_btn,
                        MacroModAction::CycleModSourceWave(active_source.source_id),
                    );
                }
            });
        }
    });
}

fn build_route_list_column(
    state: &MacroModWorkspaceState,
    metrics: MacroModViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let col_card = ElevationCard::sunken()
        .with_flex_grow(1.0)
        .with_spacing(SpacingScale::Standard)
        .with_radius(RadiusScale::Control);

    col_card.build(macro_mod_key("daw_mod_routes_col"), view, |col| {
        col.text(
            macro_mod_key("daw_mod_routes_title"),
            COPY_SECTION_MOD_ROUTES,
            text_style(TypographyRole::Body),
        );

        if state.routes.is_empty() {
            col.text(
                macro_mod_key("daw_mod_routes_empty"),
                COPY_BADGE_NO_ROUTES,
                text_style(TypographyRole::CaptionLabel),
            );
            return;
        }

        for route in &state.routes {
            let row_key = macro_mod_key("daw_mod_route_row") ^ route.route_id;
            let row_card = ElevationCard::raised()
                .row()
                .with_width(Dim::percent(100.0))
                .with_spacing(SpacingScale::Compact)
                .with_radius(RadiusScale::Control);

            row_card.build(row_key, col, |row| {
                let src_name = state
                    .source_name(route.source_id)
                    .unwrap_or(COPY_SECTION_MOD_SOURCES);
                let route_label = format!("{src_name} → {}", route.target_label);
                row.text(
                    row_key ^ 0x3001,
                    if metrics.compact {
                        truncate_with_ellipsis(&route_label, 18)
                    } else {
                        route_label
                    },
                    text_style(TypographyRole::Body),
                );

                let depth_minus = ButtonDesc::new(Rect::ZERO, COPY_BTN_DEPTH_MINUS)
                    .with_variant(ButtonVariant::Subtle)
                    .compact();
                row.button_action(
                    row_key ^ 0x3002,
                    depth_minus,
                    MacroModAction::NudgeRouteDepth {
                        route_id: route.route_id,
                        delta: -0.1,
                    },
                );

                let slider_size = Vec2::new(metrics.depth_bar_width_px, 20.0);
                let slider_cmds = build_depth_slider_draw_commands(
                    route.depth,
                    route.enabled,
                    state.theme_id,
                    slider_size,
                );
                let slider_key = row_key ^ 0x3003;
                row.canvas_draw_list(slider_key, Some(slider_size), slider_cmds);
                row.declare_semantic(
                    slider_key,
                    Role::Slider,
                    format!(
                        "{} {}",
                        COPY_LABEL_DEPTH,
                        format_percent_signed(route.depth)
                    ),
                );

                let depth_plus = ButtonDesc::new(Rect::ZERO, COPY_BTN_DEPTH_PLUS)
                    .with_variant(ButtonVariant::Subtle)
                    .compact();
                row.button_action(
                    row_key ^ 0x3004,
                    depth_plus,
                    MacroModAction::NudgeRouteDepth {
                        route_id: route.route_id,
                        delta: 0.1,
                    },
                );

                row.badge(
                    row_key ^ 0x3005,
                    BadgeDesc::label(format_percent_signed(route.depth)),
                );

                let via_name = route.via_source_id.and_then(|vid| state.source_name(vid));
                let via_btn = ButtonDesc::new(Rect::ZERO, format_via_source_label(via_name))
                    .with_variant(ButtonVariant::Subtle)
                    .compact();
                row.button_action(
                    row_key ^ 0x3006,
                    via_btn,
                    MacroModAction::CycleRouteViaSource(route.route_id),
                );

                let polarity_btn = ButtonDesc::new(
                    Rect::ZERO,
                    format!("{}: {}", COPY_LABEL_POLARITY, route.polarity.label()),
                )
                .with_variant(ButtonVariant::Subtle)
                .compact();
                row.button_action(
                    row_key ^ 0x3007,
                    polarity_btn,
                    MacroModAction::ToggleRoutePolarity(route.route_id),
                );

                let curve_btn = ButtonDesc::new(
                    Rect::ZERO,
                    format!("{}: {}", COPY_LABEL_CURVE, route.curve.label()),
                )
                .with_variant(ButtonVariant::Subtle)
                .compact();
                row.button_action(
                    row_key ^ 0x3008,
                    curve_btn,
                    MacroModAction::CycleRouteCurve(route.route_id),
                );

                let enable_label = if route.enabled {
                    COPY_BTN_ROUTE_ENABLED
                } else {
                    COPY_BTN_ROUTE_BYPASSED
                };
                let enable_btn = ButtonDesc::new(Rect::ZERO, enable_label)
                    .with_variant(if route.enabled {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact();
                row.button_action(
                    row_key ^ 0x3009,
                    enable_btn,
                    MacroModAction::ToggleRouteEnabled(route.route_id),
                );

                let remove_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_REMOVE_ROUTE)
                    .with_variant(ButtonVariant::Subtle)
                    .compact();
                row.button_action(
                    row_key ^ 0x300A,
                    remove_btn,
                    MacroModAction::RemoveModRoute(route.route_id),
                );
            });
        }
    });
}
