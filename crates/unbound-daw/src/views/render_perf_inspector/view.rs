use unbound_app::Edges;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::render_perf_inspector::copy::{
    COPY_ACC_ROOT, COPY_ACC_SUMMARY_ROW, COPY_ACC_TREND_CANVAS, COPY_ACTION_COLLAPSE,
    COPY_ACTION_EXPAND, COPY_ACTION_RESET, COPY_ACTION_RUN_STRESS, COPY_CHART_FRAME_TARGET_60,
    COPY_CHART_FRAME_TARGET_120, COPY_CHART_FRAME_TREND_TITLE, COPY_CHART_LOAD_DIST_TITLE,
    COPY_CHART_STRESS_PASS, COPY_CHART_STRESS_READY, COPY_LAYER_AUTOMATION, COPY_LAYER_DYNAMIC,
    COPY_LAYER_METERS, COPY_LAYER_PIANO_ROLL, COPY_LAYER_TIMELINE, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_QUALITY_SECTION, COPY_SCALE_PREVIEW_LABEL,
    COPY_STRESS_CACHE_SPEEDUP_PREFIX, COPY_STRESS_PIXEL_ALIGN_OK, COPY_STRESS_PRIMITIVE_OK,
    COPY_STRESS_SUMMARY_TITLE, COPY_UNIT_MS,
};
use crate::views::render_perf_inspector::state::{
    KEY_PERF_CONTROLS_BAR, KEY_PERF_FOOTER_BAR, KEY_PERF_HEADER, KEY_PERF_MAIN_CANVAS,
    KEY_PERF_QUALITY_BTN_BASE, KEY_PERF_RESET_BTN, KEY_PERF_ROOT, KEY_PERF_SCALE_BTN_BASE,
    KEY_PERF_STRESS_BTN, KEY_PERF_TOGGLE_BTN, RENDER_PERF_INSPECTOR_MAX_FRAME_PRIMITIVES,
    RenderHealthLevel, RenderPerfInspectorAction, RenderPerfInspectorState,
    RenderPerfInspectorViewportMetrics, RenderQualityPreference, indexed_perf_key, perf_ui_key,
};
use crate::views::render_perf_inspector::stress_bench_suite::{
    STRESS_HIDPI_SCALES, snap_edge_to_physical, snap_hairline_center_to_physical,
    snap_rect_to_physical,
};
use crate::views::render_perf_inspector::theme_bridge::RenderPerfThemeBridge;

#[must_use]
pub fn build_render_perf_canvas_commands(
    state: &RenderPerfInspectorState,
    canvas_size: Vec2,
    scale_factor: f32,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let bridge = RenderPerfThemeBridge::from_theme_id(state.theme_id);
    let w = canvas_size.x.max(560.0);
    let h = canvas_size.y.max(240.0);
    let scale = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };

    let mut cmds = Vec::with_capacity(200);

    let bg_rect = snap_rect_to_physical(Rect::new(0.0, 0.0, w, h), scale);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bg_rect,
        radii: [10.0; 4],
        fill: RenderPerfThemeBridge::draw(bridge.panel_bg),
        stroke: RenderPerfThemeBridge::draw(bridge.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = if compact { 12.0 } else { 16.0 };
    let kpi_h = if compact { 72.0 } else { 84.0 };
    let kpi_gap = if compact { 8.0 } else { 12.0 };
    let kpi_count = 5usize;
    let kpi_w = ((w - pad * 2.0 - kpi_gap * (kpi_count as f32 - 1.0)) / kpi_count as f32).max(96.0);

    let health_color = match state.summary.health_level {
        RenderHealthLevel::Smooth => bridge.status_ok,
        RenderHealthLevel::Steady => bridge.status_warn,
        RenderHealthLevel::Busy => bridge.status_error,
    };

    let kpi_items: [(&str, &str, unbound_ui::widgets::Draw2dColor); 5] = [
        (
            state.summary.fluency_label,
            &state.summary.fluency_value,
            RenderPerfThemeBridge::draw(health_color),
        ),
        (
            state.summary.draw_cost_label,
            &state.summary.draw_cost_value,
            RenderPerfThemeBridge::draw(bridge.chart_line_primary),
        ),
        (
            state.summary.reuse_rate_label,
            &state.summary.reuse_rate_value,
            RenderPerfThemeBridge::draw(bridge.status_ok),
        ),
        (
            state.summary.scale_label,
            &state.summary.scale_value,
            RenderPerfThemeBridge::draw(bridge.accent_primary),
        ),
        (
            state.summary.mode_label,
            state.summary.mode_value,
            RenderPerfThemeBridge::draw(bridge.text_primary),
        ),
    ];

    for (idx, (label, value, accent)) in kpi_items.iter().enumerate() {
        let kx = pad + (idx as f32) * (kpi_w + kpi_gap);
        let card_rect = snap_rect_to_physical(Rect::new(kx, pad, kpi_w, kpi_h), scale);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [8.0; 4],
            fill: RenderPerfThemeBridge::draw(bridge.card_bg),
            stroke: RenderPerfThemeBridge::draw(bridge.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let bar_rect = snap_rect_to_physical(
            Rect::new(
                card_rect.origin.x + 1.0,
                card_rect.origin.y + 8.0,
                3.0,
                kpi_h - 16.0,
            ),
            scale,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bar_rect,
            radii: [2.0; 4],
            fill: *accent,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let label_y = snap_edge_to_physical(card_rect.origin.y + 12.0, scale);
        cmds.push(Draw2dCommand::text(
            Rect::new(card_rect.origin.x + 12.0, label_y, kpi_w - 18.0, 16.0),
            *label,
            if compact { 11.0 } else { 12.0 },
            RenderPerfThemeBridge::draw(bridge.text_secondary),
        ));

        let val_y = snap_edge_to_physical(
            card_rect.origin.y + if compact { 36.0 } else { 42.0 },
            scale,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(card_rect.origin.x + 12.0, val_y, kpi_w - 18.0, 24.0),
            *value,
            if compact { 15.0 } else { 18.0 },
            RenderPerfThemeBridge::draw(bridge.text_primary),
        ));
    }

    if !state.expanded {
        let strip_y = pad + kpi_h + 12.0;
        let strip_h = (h - strip_y - pad).max(48.0);
        let strip_rect =
            snap_rect_to_physical(Rect::new(pad, strip_y, w - pad * 2.0, strip_h), scale);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: strip_rect,
            radii: [8.0; 4],
            fill: RenderPerfThemeBridge::draw(bridge.chart_bg),
            stroke: RenderPerfThemeBridge::draw(bridge.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip_rect.origin.x + 14.0,
                snap_edge_to_physical(strip_rect.origin.y + 14.0, scale),
                strip_rect.size.x - 28.0,
                22.0,
            ),
            &state.status_notice,
            13.0,
            RenderPerfThemeBridge::draw(bridge.text_primary),
        ));
        return cmds;
    }

    let body_y = pad + kpi_h + (if compact { 10.0 } else { 14.0 });
    let body_h = (h - body_y - pad).max(160.0);
    let col_gap = if compact { 10.0 } else { 14.0 };
    let left_w = ((w - pad * 2.0 - col_gap) * 0.56).max(280.0);
    let right_w = (w - pad * 2.0 - col_gap - left_w).max(220.0);

    let left_rect = snap_rect_to_physical(Rect::new(pad, body_y, left_w, body_h), scale);
    let right_rect = snap_rect_to_physical(
        Rect::new(pad + left_w + col_gap, body_y, right_w, body_h),
        scale,
    );

    push_frame_trend_panel(&mut cmds, &bridge, state, left_rect, scale, compact);
    push_load_distribution_panel(&mut cmds, &bridge, state, right_rect, scale, compact);

    cmds.truncate(RENDER_PERF_INSPECTOR_MAX_FRAME_PRIMITIVES);
    cmds
}

fn push_frame_trend_panel(
    cmds: &mut Vec<Draw2dCommand>,
    bridge: &RenderPerfThemeBridge,
    state: &RenderPerfInspectorState,
    rect: Rect,
    scale: f32,
    compact: bool,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: RenderPerfThemeBridge::draw(bridge.card_bg),
        stroke: RenderPerfThemeBridge::draw(bridge.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let inner_pad = if compact { 10.0 } else { 14.0 };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + inner_pad,
            snap_edge_to_physical(rect.origin.y + 10.0, scale),
            rect.size.x * 0.62,
            18.0,
        ),
        COPY_CHART_FRAME_TREND_TITLE,
        if compact { 12.0 } else { 13.5 },
        RenderPerfThemeBridge::draw(bridge.text_primary),
    ));

    let percentile_text = format!(
        "中位 {:.1} / 高位 {:.1} / 峰值 {:.1} {}",
        state.snapshot.p50_frame_ms,
        state.snapshot.p95_frame_ms,
        state.snapshot.p99_frame_ms,
        COPY_UNIT_MS
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x * 0.48,
            snap_edge_to_physical(rect.origin.y + 11.0, scale),
            rect.size.x * 0.50 - inner_pad,
            16.0,
        ),
        &percentile_text,
        if compact { 10.5 } else { 11.5 },
        RenderPerfThemeBridge::draw(bridge.text_secondary),
    ));

    let chart_top = rect.origin.y + 34.0;
    let footer_h = if compact { 44.0 } else { 52.0 };
    let chart_h = (rect.size.y - 34.0 - footer_h - inner_pad).max(80.0);
    let chart_rect = snap_rect_to_physical(
        Rect::new(
            rect.origin.x + inner_pad,
            chart_top,
            rect.size.x - inner_pad * 2.0,
            chart_h,
        ),
        scale,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: chart_rect,
        radii: [6.0; 4],
        fill: RenderPerfThemeBridge::draw(bridge.chart_bg),
        stroke: RenderPerfThemeBridge::draw(bridge.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let max_ms = 20.0_f32;
    for grid_step in 1..4usize {
        let ratio = (grid_step as f32) / 4.0;
        let gy = snap_hairline_center_to_physical(
            chart_rect.origin.y + chart_rect.size.y * ratio,
            scale,
        );
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(chart_rect.origin.x + 1.0, gy),
            end: Vec2::new(chart_rect.origin.x + chart_rect.size.x - 1.0, gy),
            color: RenderPerfThemeBridge::draw(bridge.chart_grid),
            width: 1.0,
            opacity: 0.65,
        });
    }

    let y_120 = snap_hairline_center_to_physical(
        chart_rect.origin.y + chart_rect.size.y * (1.0 - (8.33 / max_ms).clamp(0.0, 1.0)),
        scale,
    );
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(chart_rect.origin.x + 2.0, y_120),
        end: Vec2::new(chart_rect.origin.x + chart_rect.size.x - 2.0, y_120),
        color: RenderPerfThemeBridge::draw(bridge.chart_target_ok),
        width: 1.0,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            chart_rect.origin.x + 8.0,
            snap_edge_to_physical(y_120 - 14.0, scale),
            120.0,
            14.0,
        ),
        format!("{COPY_CHART_FRAME_TARGET_120} 8.3{COPY_UNIT_MS}"),
        10.0,
        RenderPerfThemeBridge::draw(bridge.text_secondary),
    ));

    let y_60 = snap_hairline_center_to_physical(
        chart_rect.origin.y + chart_rect.size.y * (1.0 - (16.67 / max_ms).clamp(0.0, 1.0)),
        scale,
    );
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(chart_rect.origin.x + 2.0, y_60),
        end: Vec2::new(chart_rect.origin.x + chart_rect.size.x - 2.0, y_60),
        color: RenderPerfThemeBridge::draw(bridge.chart_target_warn),
        width: 1.0,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            chart_rect.origin.x + 8.0,
            snap_edge_to_physical(y_60 - 14.0, scale),
            128.0,
            14.0,
        ),
        format!("{COPY_CHART_FRAME_TARGET_60} 16.7{COPY_UNIT_MS}"),
        10.0,
        RenderPerfThemeBridge::draw(bridge.text_secondary),
    ));

    let samples = &state.snapshot.history_frame_ms;
    if samples.len() >= 2 {
        let count = samples.len().min(48);
        let start_idx = samples.len() - count;
        let slice = &samples[start_idx..];
        let step_x = (chart_rect.size.x - 16.0) / (count.saturating_sub(1).max(1) as f32);
        let mut points = Vec::with_capacity(count);
        for (i, sample) in slice.iter().copied().enumerate() {
            let clamped = if sample.is_finite() {
                sample.clamp(0.5, max_ms)
            } else {
                4.0
            };
            let px = snap_edge_to_physical(chart_rect.origin.x + 8.0 + (i as f32) * step_x, scale);
            let py = snap_edge_to_physical(
                chart_rect.origin.y + chart_rect.size.y * (1.0 - clamped / max_ms),
                scale,
            );
            points.push(Vec2::new(px, py));
        }

        cmds.push(Draw2dCommand::Polyline {
            points,
            color: RenderPerfThemeBridge::draw(bridge.chart_line_primary),
            width: 2.0,
            closed: false,
            opacity: 1.0,
        });
    }

    let badge_y = chart_rect.origin.y + chart_rect.size.y + 10.0;
    let badge_rect = snap_rect_to_physical(
        Rect::new(
            rect.origin.x + inner_pad,
            badge_y,
            rect.size.x - inner_pad * 2.0,
            footer_h - 12.0,
        ),
        scale,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: RenderPerfThemeBridge::draw(bridge.badge_bg),
        stroke: RenderPerfThemeBridge::draw(bridge.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let stress_line = if let Some(report) = &state.last_stress_report {
        format!(
            "{} · {} 轨 / {} 音符 / {} 自动化点",
            if report.all_passed {
                COPY_CHART_STRESS_PASS
            } else {
                COPY_CHART_STRESS_READY
            },
            report.track_count,
            report.note_count,
            report.automation_point_count
        )
    } else {
        COPY_CHART_STRESS_READY.to_string()
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 10.0,
            snap_edge_to_physical(badge_rect.origin.y + 9.0, scale),
            badge_rect.size.x - 20.0,
            18.0,
        ),
        &stress_line,
        if compact { 11.0 } else { 12.0 },
        RenderPerfThemeBridge::draw(bridge.text_primary),
    ));
}

fn push_load_distribution_panel(
    cmds: &mut Vec<Draw2dCommand>,
    bridge: &RenderPerfThemeBridge,
    state: &RenderPerfInspectorState,
    rect: Rect,
    scale: f32,
    compact: bool,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: RenderPerfThemeBridge::draw(bridge.card_bg),
        stroke: RenderPerfThemeBridge::draw(bridge.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let inner_pad = if compact { 10.0 } else { 14.0 };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + inner_pad,
            snap_edge_to_physical(rect.origin.y + 10.0, scale),
            rect.size.x - inner_pad * 2.0,
            18.0,
        ),
        COPY_CHART_LOAD_DIST_TITLE,
        if compact { 12.0 } else { 13.5 },
        RenderPerfThemeBridge::draw(bridge.text_primary),
    ));

    let layers: [(&str, &str, unbound_ui::widgets::Draw2dColor); 5] = [
        (
            "timeline",
            COPY_LAYER_TIMELINE,
            RenderPerfThemeBridge::draw(bridge.bar_timeline),
        ),
        (
            "piano_roll",
            COPY_LAYER_PIANO_ROLL,
            RenderPerfThemeBridge::draw(bridge.bar_piano_roll),
        ),
        (
            "automation",
            COPY_LAYER_AUTOMATION,
            RenderPerfThemeBridge::draw(bridge.bar_automation),
        ),
        (
            "meters",
            COPY_LAYER_METERS,
            RenderPerfThemeBridge::draw(bridge.bar_meters),
        ),
        (
            "dynamic",
            COPY_LAYER_DYNAMIC,
            RenderPerfThemeBridge::draw(bridge.bar_dynamic),
        ),
    ];

    let total_limit = state.snapshot.primitive_limit.max(1) as f32;
    let row_start_y = rect.origin.y + 38.0;
    let row_step = if compact { 32.0 } else { 38.0 };
    let bar_w = (rect.size.x - inner_pad * 2.0).max(120.0);

    for (idx, (key, label, fill_color)) in layers.iter().enumerate() {
        let count = state
            .snapshot
            .layer_breakdown
            .get(*key)
            .copied()
            .unwrap_or(0);
        let ry = row_start_y + (idx as f32) * row_step;

        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + inner_pad,
                snap_edge_to_physical(ry, scale),
                bar_w * 0.65,
                15.0,
            ),
            *label,
            if compact { 11.0 } else { 12.0 },
            RenderPerfThemeBridge::draw(bridge.text_primary),
        ));

        let count_label = format!("{count} 项");
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + inner_pad + bar_w * 0.72,
                snap_edge_to_physical(ry, scale),
                bar_w * 0.28,
                15.0,
            ),
            &count_label,
            if compact { 10.5 } else { 11.5 },
            RenderPerfThemeBridge::draw(bridge.text_secondary),
        ));

        let track_rect = snap_rect_to_physical(
            Rect::new(rect.origin.x + inner_pad, ry + 17.0, bar_w, 8.0),
            scale,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: track_rect,
            radii: [4.0; 4],
            fill: RenderPerfThemeBridge::draw(bridge.bar_track_bg),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let fill_ratio = ((count as f32) / (total_limit * 0.25)).clamp(0.04, 1.0);
        let fill_rect = snap_rect_to_physical(
            Rect::new(
                track_rect.origin.x,
                track_rect.origin.y,
                (track_rect.size.x * fill_ratio).max(6.0),
                track_rect.size.y,
            ),
            scale,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: fill_rect,
            radii: [4.0; 4],
            fill: *fill_color,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let checks_y = row_start_y + 5.0 * row_step + 8.0;
    let remaining_h = (rect.origin.y + rect.size.y - checks_y - inner_pad).max(52.0);
    let check_box = snap_rect_to_physical(
        Rect::new(rect.origin.x + inner_pad, checks_y, bar_w, remaining_h),
        scale,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: check_box,
        radii: [6.0; 4],
        fill: RenderPerfThemeBridge::draw(bridge.chart_bg),
        stroke: RenderPerfThemeBridge::draw(bridge.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            check_box.origin.x + 10.0,
            snap_edge_to_physical(check_box.origin.y + 8.0, scale),
            check_box.size.x - 20.0,
            16.0,
        ),
        COPY_STRESS_SUMMARY_TITLE,
        if compact { 11.0 } else { 12.0 },
        RenderPerfThemeBridge::draw(bridge.text_primary),
    ));

    let detail_line = format!(
        "{} ({:.1} 像素) · {} {:.0}% · {} {}/{}",
        COPY_STRESS_PIXEL_ALIGN_OK,
        state.snapshot.hidpi_alignment_error_px,
        COPY_STRESS_CACHE_SPEEDUP_PREFIX,
        state.snapshot.playback_speedup_percent,
        COPY_STRESS_PRIMITIVE_OK,
        state.snapshot.primitive_count,
        state.snapshot.primitive_limit
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            check_box.origin.x + 10.0,
            snap_edge_to_physical(check_box.origin.y + 28.0, scale),
            check_box.size.x - 20.0,
            18.0,
        ),
        &detail_line,
        if compact { 10.0 } else { 11.0 },
        RenderPerfThemeBridge::draw(bridge.text_secondary),
    ));
}

pub fn build_render_perf_inspector_view(
    state: &RenderPerfInspectorState,
    metrics: RenderPerfInspectorViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width))
        .height(Dim::px(metrics.viewport_height))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(16.0, 12.0, 16.0, 12.0))
        .gap(8.0);

    view.container(KEY_PERF_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(12.0, 8.0, 12.0, 8.0))
            .gap(10.0);

        root.container(KEY_PERF_HEADER, header_desc, |header| {
            header.text(
                perf_ui_key("daw_render_perf_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(if metrics.compact { 14.0 } else { 16.0 }),
            );
            header.text(
                perf_ui_key("daw_render_perf_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(if metrics.compact { 11.0 } else { 12.0 }),
            );
            header.badge(
                perf_ui_key("daw_render_perf_health_badge"),
                BadgeDesc::label(state.summary.health_badge),
            );
            let toggle_label = if state.expanded {
                COPY_ACTION_COLLAPSE
            } else {
                COPY_ACTION_EXPAND
            };
            let toggle_btn = ButtonDesc::new(Rect::ZERO, toggle_label)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(toggle_label);
            header.button_action(
                KEY_PERF_TOGGLE_BTN,
                toggle_btn,
                RenderPerfInspectorAction::ToggleExpanded,
            );
        });

        let controls_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(12.0, 6.0, 12.0, 6.0))
            .gap(8.0);

        root.container(KEY_PERF_CONTROLS_BAR, controls_desc, |bar| {
            bar.badge(
                perf_ui_key("daw_render_perf_quality_lbl"),
                BadgeDesc::label(COPY_QUALITY_SECTION),
            );
            for (idx, pref) in RenderQualityPreference::ALL.iter().copied().enumerate() {
                let selected = state.quality_preference == pref;
                let btn = ButtonDesc::new(Rect::ZERO, pref.label())
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(pref.label());
                bar.button_action(
                    indexed_perf_key(KEY_PERF_QUALITY_BTN_BASE, idx),
                    btn,
                    RenderPerfInspectorAction::SelectQuality(pref),
                );
            }

            bar.badge(
                perf_ui_key("daw_render_perf_scale_lbl"),
                BadgeDesc::label(COPY_SCALE_PREVIEW_LABEL),
            );
            for (idx, scale) in STRESS_HIDPI_SCALES.iter().copied().enumerate() {
                let selected = (state.snapshot.display_scale - scale).abs() < 0.01;
                let scale_text = format!("{scale:.2}×");
                let btn = ButtonDesc::new(Rect::ZERO, scale_text.clone())
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("{COPY_SCALE_PREVIEW_LABEL} {scale_text}"));
                bar.button_action(
                    indexed_perf_key(KEY_PERF_SCALE_BTN_BASE, idx),
                    btn,
                    RenderPerfInspectorAction::SelectScalePreview(scale),
                );
            }

            let stress_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_RUN_STRESS)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_ACTION_RUN_STRESS);
            bar.button_action(
                KEY_PERF_STRESS_BTN,
                stress_btn,
                RenderPerfInspectorAction::RunStressBenchmark,
            );

            let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_ACTION_RESET)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACTION_RESET);
            bar.button_action(
                KEY_PERF_RESET_BTN,
                reset_btn,
                RenderPerfInspectorAction::ResetMetrics,
            );
        });

        let cmds = build_render_perf_canvas_commands(
            state,
            metrics.canvas_size,
            metrics.scale_factor,
            metrics.compact,
        );
        root.canvas_draw_list(KEY_PERF_MAIN_CANVAS, Some(metrics.canvas_size), cmds);
        root.declare_semantic(KEY_PERF_MAIN_CANVAS, Role::Group, COPY_ACC_TREND_CANVAS);

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(12.0, 6.0, 12.0, 6.0))
            .gap(10.0);

        root.container(KEY_PERF_FOOTER_BAR, footer_desc, |footer| {
            footer.badge(
                perf_ui_key("daw_render_perf_pref_desc"),
                BadgeDesc::label(state.summary.preference_description),
            );
            footer.text(
                perf_ui_key("daw_render_perf_status_notice"),
                &state.status_notice,
                TextStyle::sized(if metrics.compact { 11.0 } else { 12.0 }),
            );
        });
        root.declare_semantic(KEY_PERF_FOOTER_BAR, Role::Group, COPY_ACC_SUMMARY_ROW);
        root.declare_semantic(KEY_PERF_ROOT, Role::Group, COPY_ACC_ROOT);
    });
}
