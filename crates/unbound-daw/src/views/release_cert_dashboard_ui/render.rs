use unbound_app::Edges;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::release_cert_dashboard_ui::copy::{
    COPY_ACC_FOOTER, COPY_ACC_HEADER, COPY_ACC_MAIN_CANVAS, COPY_ACC_ROOT, COPY_ACTION_COMPACT_OFF,
    COPY_ACTION_COMPACT_ON, COPY_ACTION_RESET_CERT, COPY_ACTION_RUN_128_CERT,
    COPY_BANNER_FINGERPRINT_LABEL, COPY_BANNER_REPLAY_CERTIFIED, COPY_BANNER_REPLAY_MISMATCH,
    COPY_BANNER_SIGNAL_CLEAN, COPY_BANNER_SIGNAL_FAULT, COPY_BANNER_XRUN_NONZERO,
    COPY_BANNER_XRUN_ZERO, COPY_DASHBOARD_SUBTITLE, COPY_DASHBOARD_TITLE, COPY_FILTER_LABEL,
    COPY_SERIES_LABEL,
};
use crate::views::release_cert_dashboard_ui::sla_cards::render_sla_grid;
use crate::views::release_cert_dashboard_ui::state::{
    KEY_CERT_COMPACT_BTN, KEY_CERT_CONTROLS_BAR, KEY_CERT_FILTER_BTN_BASE, KEY_CERT_FOOTER_BAR,
    KEY_CERT_HEADER, KEY_CERT_MAIN_CANVAS, KEY_CERT_RESET_BTN, KEY_CERT_ROOT, KEY_CERT_RUN_BTN,
    KEY_CERT_SERIES_BTN_BASE, RELEASE_CERT_DASHBOARD_MAX_PRIMITIVES, ReleaseCertDashboardAction,
    ReleaseCertDashboardState, ReleaseCertViewportMetrics, ReleaseGateVerdict, ScenarioFilterMode,
    TelemetrySeriesMode, cert_ui_key, indexed_cert_key,
};
use crate::views::release_cert_dashboard_ui::telemetry_chart::{
    render_scenario_matrix_table, render_telemetry_trend_chart,
};
use crate::views::release_cert_dashboard_ui::theme_bridge::ReleaseCertThemeBridge;

#[must_use]
fn snap_edge(value: f32, scale: f32) -> f32 {
    if scale > 0.0 && scale.is_finite() {
        (value * scale).round() / scale
    } else {
        value.round()
    }
}

#[must_use]
fn snap_rect(rect: Rect, scale: f32) -> Rect {
    let x0 = snap_edge(rect.origin.x, scale);
    let y0 = snap_edge(rect.origin.y, scale);
    let x1 = snap_edge(rect.origin.x + rect.size.x, scale);
    let y1 = snap_edge(rect.origin.y + rect.size.y, scale);
    Rect::new(x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0))
}

#[must_use]
pub fn build_release_cert_canvas_commands(
    state: &ReleaseCertDashboardState,
    canvas_size: Vec2,
    scale_factor: f32,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let bridge = ReleaseCertThemeBridge::from_theme_id(state.theme_id);
    let w = canvas_size.x.max(640.0);
    let h = canvas_size.y.max(380.0);
    let scale = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };

    let mut cmds = Vec::with_capacity(240);

    let bg_rect = snap_rect(Rect::new(0.0, 0.0, w, h), scale);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bg_rect,
        radii: [10.0; 4],
        fill: ReleaseCertThemeBridge::draw(bridge.panel_bg),
        stroke: ReleaseCertThemeBridge::draw(bridge.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = if compact { 12.0 } else { 16.0 };
    let banner_h = if compact { 40.0 } else { 46.0 };
    let banner_rect = snap_rect(Rect::new(pad, pad, w - pad * 2.0, banner_h), scale);
    let verdict_color = match state.snapshot.global_verdict {
        ReleaseGateVerdict::Approved => ReleaseCertThemeBridge::draw(bridge.status_ok),
        ReleaseGateVerdict::DegradedWarning => ReleaseCertThemeBridge::draw(bridge.status_warn),
        ReleaseGateVerdict::Blocked => ReleaseCertThemeBridge::draw(bridge.status_error),
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: banner_rect,
        radii: [8.0; 4],
        fill: ReleaseCertThemeBridge::draw(bridge.card_bg),
        stroke: verdict_color,
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let pill_w = if compact { 116.0 } else { 132.0 };
    let pill_rect = snap_rect(
        Rect::new(
            banner_rect.origin.x + 10.0,
            banner_rect.origin.y + 8.0,
            pill_w,
            banner_h - 16.0,
        ),
        scale,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: pill_rect,
        radii: [6.0; 4],
        fill: verdict_color,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            pill_rect.origin.x + 10.0,
            snap_edge(pill_rect.origin.y + 6.0, scale),
            pill_rect.size.x - 16.0,
            18.0,
        ),
        state.snapshot.global_verdict.label(),
        if compact { 11.0 } else { 12.0 },
        ReleaseCertThemeBridge::draw(bridge.text_on_accent),
    ));

    let fp_text = format!(
        "{}: {}",
        COPY_BANNER_FINGERPRINT_LABEL, state.snapshot.golden_checksum_fingerprint
    );
    let replay_label = if state.snapshot.rt_replay_certified {
        COPY_BANNER_REPLAY_CERTIFIED
    } else {
        COPY_BANNER_REPLAY_MISMATCH
    };
    let xrun_label = if state.snapshot.xrun_total == 0 {
        COPY_BANNER_XRUN_ZERO
    } else {
        COPY_BANNER_XRUN_NONZERO
    };
    let signal_label = if state.snapshot.nan_inf_total == 0 {
        COPY_BANNER_SIGNAL_CLEAN
    } else {
        COPY_BANNER_SIGNAL_FAULT
    };
    let banner_detail = format!("{fp_text}  ·  {replay_label}  ·  {xrun_label}  ·  {signal_label}");
    cmds.push(Draw2dCommand::text(
        Rect::new(
            pill_rect.origin.x + pill_rect.size.x + 14.0,
            snap_edge(banner_rect.origin.y + (banner_h - 16.0) * 0.5, scale),
            (banner_rect.size.x - pill_w - 34.0).max(200.0),
            18.0,
        ),
        &banner_detail,
        if compact { 10.5 } else { 11.5 },
        ReleaseCertThemeBridge::draw(bridge.text_primary),
    ));

    let sla_top = banner_rect.origin.y + banner_rect.size.y + pad;
    let sla_h = if state.compact_summary {
        (h - sla_top - pad).max(160.0)
    } else if compact {
        166.0
    } else {
        186.0
    };
    let sla_bounds = Rect::new(pad, sla_top, w - pad * 2.0, sla_h);
    let cards = state.snapshot.build_sla_cards();
    render_sla_grid(&cards, &bridge, sla_bounds, scale, compact, &mut cmds);

    if !state.compact_summary {
        let lower_top = sla_top + sla_h + pad;
        let lower_h = (h - lower_top - pad).max(140.0);
        let gap = if compact { 10.0 } else { 14.0 };
        let inner_w = w - pad * 2.0;
        let matrix_w = ((inner_w - gap) * 0.57).max(320.0);
        let chart_w = (inner_w - gap - matrix_w).max(220.0);

        let matrix_bounds = Rect::new(pad, lower_top, matrix_w, lower_h);
        render_scenario_matrix_table(state, &bridge, matrix_bounds, scale, compact, &mut cmds);

        let chart_bounds = Rect::new(pad + matrix_w + gap, lower_top, chart_w, lower_h);
        render_telemetry_trend_chart(state, &bridge, chart_bounds, scale, compact, &mut cmds);
    }

    if cmds.len() > RELEASE_CERT_DASHBOARD_MAX_PRIMITIVES {
        cmds.truncate(RELEASE_CERT_DASHBOARD_MAX_PRIMITIVES);
    }
    cmds
}

#[must_use]
pub fn count_release_cert_frame_primitives(
    state: &ReleaseCertDashboardState,
    metrics: ReleaseCertViewportMetrics,
) -> usize {
    build_release_cert_canvas_commands(
        state,
        metrics.canvas_size,
        metrics.scale_factor,
        metrics.compact,
    )
    .len()
}

pub fn build_release_cert_dashboard_view(
    state: &ReleaseCertDashboardState,
    metrics: ReleaseCertViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width))
        .height(Dim::px(metrics.viewport_height))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(16.0, 12.0, 16.0, 12.0))
        .gap(8.0);

    view.container(KEY_CERT_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(12.0, 8.0, 12.0, 8.0))
            .gap(10.0);

        root.container(KEY_CERT_HEADER, header_desc, |header| {
            header.text(
                cert_ui_key("daw_release_cert_title"),
                COPY_DASHBOARD_TITLE,
                TextStyle::sized(if metrics.compact { 14.0 } else { 16.0 }),
            );
            header.text(
                cert_ui_key("daw_release_cert_subtitle"),
                COPY_DASHBOARD_SUBTITLE,
                TextStyle::sized(if metrics.compact { 11.0 } else { 12.0 }),
            );
            header.badge(
                cert_ui_key("daw_release_cert_verdict_badge"),
                BadgeDesc::label(state.snapshot.global_verdict.label()),
            );

            let run_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_RUN_128_CERT)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_ACTION_RUN_128_CERT);
            header.button_action(
                KEY_CERT_RUN_BTN,
                run_btn,
                ReleaseCertDashboardAction::Run128TrackCert,
            );
        });
        root.declare_semantic(KEY_CERT_HEADER, Role::Group, COPY_ACC_HEADER);

        let controls_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(12.0, 6.0, 12.0, 6.0))
            .gap(8.0);

        root.container(KEY_CERT_CONTROLS_BAR, controls_desc, |bar| {
            bar.badge(
                cert_ui_key("daw_release_cert_filter_lbl"),
                BadgeDesc::label(COPY_FILTER_LABEL),
            );
            for (idx, mode) in ScenarioFilterMode::ALL.iter().copied().enumerate() {
                let selected = state.filter_mode == mode;
                let btn = ButtonDesc::new(Rect::ZERO, mode.label())
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(mode.label());
                bar.button_action(
                    indexed_cert_key(KEY_CERT_FILTER_BTN_BASE, idx),
                    btn,
                    ReleaseCertDashboardAction::SetScenarioFilter(mode),
                );
            }

            bar.badge(
                cert_ui_key("daw_release_cert_series_lbl"),
                BadgeDesc::label(COPY_SERIES_LABEL),
            );
            for (idx, series) in TelemetrySeriesMode::ALL.iter().copied().enumerate() {
                let selected = state.telemetry_series == series;
                let btn = ButtonDesc::new(Rect::ZERO, series.label())
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(series.label());
                bar.button_action(
                    indexed_cert_key(KEY_CERT_SERIES_BTN_BASE, idx),
                    btn,
                    ReleaseCertDashboardAction::SelectTelemetrySeries(series),
                );
            }

            let compact_label = if state.compact_summary {
                COPY_ACTION_COMPACT_OFF
            } else {
                COPY_ACTION_COMPACT_ON
            };
            let compact_btn = ButtonDesc::new(Rect::ZERO, compact_label)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(compact_label);
            bar.button_action(
                KEY_CERT_COMPACT_BTN,
                compact_btn,
                ReleaseCertDashboardAction::ToggleCompactSummary,
            );

            let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_RESET_CERT)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACTION_RESET_CERT);
            bar.button_action(
                KEY_CERT_RESET_BTN,
                reset_btn,
                ReleaseCertDashboardAction::ResetCertification,
            );
        });

        let cmds = build_release_cert_canvas_commands(
            state,
            metrics.canvas_size,
            metrics.scale_factor,
            metrics.compact,
        );
        root.canvas_draw_list(KEY_CERT_MAIN_CANVAS, Some(metrics.canvas_size), cmds);
        root.declare_semantic(KEY_CERT_MAIN_CANVAS, Role::Group, COPY_ACC_MAIN_CANVAS);

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(12.0, 6.0, 12.0, 6.0))
            .gap(10.0);

        root.container(KEY_CERT_FOOTER_BAR, footer_desc, |footer| {
            footer.text(
                cert_ui_key("daw_release_cert_status_notice"),
                &state.status_notice,
                TextStyle::sized(if metrics.compact { 11.0 } else { 12.0 }),
            );
        });
        root.declare_semantic(KEY_CERT_FOOTER_BAR, Role::Group, COPY_ACC_FOOTER);
        root.declare_semantic(KEY_CERT_ROOT, Role::Group, COPY_ACC_ROOT);
    });
}
