use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::release_cert_dashboard_ui::copy::{
    COPY_CHART_REF_LIMIT, COPY_CHART_SAMPLES_LABEL, COPY_EMPTY_FILTER_NOTICE,
    COPY_SECTION_SCENARIO_MATRIX, COPY_SECTION_TREND_CHART, COPY_TABLE_COL_CPU, COPY_TABLE_COL_FPS,
    COPY_TABLE_COL_MEM, COPY_TABLE_COL_REPLAY, COPY_TABLE_COL_SCENARIO, COPY_TABLE_COL_STATUS,
    COPY_UNIT_FPS, COPY_UNIT_MIB, COPY_UNIT_TRACKS,
};
use crate::views::release_cert_dashboard_ui::state::{
    CERT_SLA_AUDIO_CPU_P99_MAX_PERCENT, CERT_SLA_MEMORY_PEAK_MAX_MIB, CERT_SLA_UI_FPS_P01_MIN,
    RELEASE_CERT_TREND_POINT_CAP, ReleaseCertDashboardState, ReleaseGateVerdict,
    TelemetrySeriesMode,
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
fn snap_hairline(value: f32, scale: f32) -> f32 {
    if scale > 0.0 && scale.is_finite() {
        ((value * scale).floor() + 0.5) / scale
    } else {
        value.floor() + 0.5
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
fn verdict_draw_color(bridge: &ReleaseCertThemeBridge, verdict: ReleaseGateVerdict) -> Draw2dColor {
    match verdict {
        ReleaseGateVerdict::Approved => ReleaseCertThemeBridge::draw(bridge.status_ok),
        ReleaseGateVerdict::DegradedWarning => ReleaseCertThemeBridge::draw(bridge.status_warn),
        ReleaseGateVerdict::Blocked => ReleaseCertThemeBridge::draw(bridge.status_error),
    }
}

pub fn render_scenario_matrix_table(
    state: &ReleaseCertDashboardState,
    bridge: &ReleaseCertThemeBridge,
    bounds: Rect,
    scale: f32,
    compact: bool,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let panel_rect = snap_rect(bounds, scale);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel_rect,
        radii: [8.0; 4],
        fill: ReleaseCertThemeBridge::draw(bridge.card_bg),
        stroke: ReleaseCertThemeBridge::draw(bridge.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = if compact { 10.0 } else { 14.0 };
    let inner_x = panel_rect.origin.x + pad;
    let inner_w = (panel_rect.size.x - pad * 2.0).max(240.0);

    cmds.push(Draw2dCommand::text(
        Rect::new(
            inner_x,
            snap_edge(panel_rect.origin.y + 10.0, scale),
            inner_w * 0.65,
            18.0,
        ),
        COPY_SECTION_SCENARIO_MATRIX,
        if compact { 12.0 } else { 13.0 },
        ReleaseCertThemeBridge::draw(bridge.text_primary),
    ));

    let rows = state.filtered_scenarios();
    let count_badge = format!("{} / {}", rows.len(), state.snapshot.scenarios.len());
    cmds.push(Draw2dCommand::text(
        Rect::new(
            inner_x + inner_w * 0.72,
            snap_edge(panel_rect.origin.y + 11.0, scale),
            inner_w * 0.28,
            16.0,
        ),
        &count_badge,
        if compact { 10.5 } else { 11.5 },
        ReleaseCertThemeBridge::draw(bridge.text_secondary),
    ));

    let col_y = snap_edge(panel_rect.origin.y + 32.0, scale);
    let col_offsets = [0.0_f32, 0.34, 0.47, 0.61, 0.73, 0.85];
    let col_widths = [0.33_f32, 0.13, 0.14, 0.12, 0.12, 0.15];
    let col_titles = [
        COPY_TABLE_COL_SCENARIO,
        COPY_TABLE_COL_CPU,
        COPY_TABLE_COL_MEM,
        COPY_TABLE_COL_FPS,
        COPY_TABLE_COL_REPLAY,
        COPY_TABLE_COL_STATUS,
    ];

    for idx in 0..col_titles.len() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                inner_x + inner_w * col_offsets[idx],
                col_y,
                inner_w * col_widths[idx],
                15.0,
            ),
            col_titles[idx],
            if compact { 10.0 } else { 11.0 },
            ReleaseCertThemeBridge::draw(bridge.text_secondary),
        ));
    }

    let div_y = snap_hairline(col_y + 18.0, scale);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(inner_x, div_y),
        end: Vec2::new(inner_x + inner_w, div_y),
        color: ReleaseCertThemeBridge::draw(bridge.divider),
        width: 1.0,
        opacity: 0.85,
    });

    if rows.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x, snap_edge(div_y + 18.0, scale), inner_w, 22.0),
            COPY_EMPTY_FILTER_NOTICE,
            if compact { 11.0 } else { 12.0 },
            ReleaseCertThemeBridge::draw(bridge.text_secondary),
        ));
        return;
    }

    let list_top = div_y + 6.0;
    let avail_h = (panel_rect.origin.y + panel_rect.size.y - list_top - pad).max(110.0);
    let row_gap = 4.0;
    let row_count = rows.len().max(1);
    let row_h =
        ((avail_h - row_gap * (row_count.saturating_sub(1) as f32)) / 5.0).clamp(24.0, 42.0);
    let font_sz = if compact { 10.0 } else { 11.0 };

    for (idx, row) in rows.iter().enumerate() {
        let ry = list_top + (idx as f32) * (row_h + row_gap);
        let is_selected = row.profile == state.selected_scenario;
        let bg = if is_selected {
            bridge.row_selected_bg
        } else if idx % 2 == 1 {
            bridge.row_alt_bg
        } else {
            bridge.recess_bg
        };
        let stroke = if is_selected {
            bridge.focus_ring
        } else {
            bridge.border_subtle
        };

        let row_rect = snap_rect(Rect::new(inner_x, ry, inner_w, row_h), scale);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [5.0; 4],
            fill: ReleaseCertThemeBridge::draw(bg),
            stroke: ReleaseCertThemeBridge::draw(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let text_y = snap_edge(row_rect.origin.y + (row_h - 14.0) * 0.5, scale);
        let scenario_text = format!(
            "{} ({}{})",
            row.profile.label(),
            row.track_count,
            COPY_UNIT_TRACKS
        );
        let cpu_text = format!("{:.1}%", row.audio_cpu_p99_percent);
        let mem_text = format!("{:.0}{}", row.peak_memory_mib, COPY_UNIT_MIB);
        let fps_text = format!("{:.0}{}", row.ui_fps_p01, COPY_UNIT_FPS);
        let replay_text = format!("{:.1e}", row.rt_offline_max_error);
        let cells = [
            scenario_text.as_str(),
            cpu_text.as_str(),
            mem_text.as_str(),
            fps_text.as_str(),
            replay_text.as_str(),
            row.verdict.label(),
        ];

        for c_idx in 0..cells.len() {
            let color = if c_idx == 5 {
                verdict_draw_color(bridge, row.verdict)
            } else if c_idx == 0 {
                ReleaseCertThemeBridge::draw(bridge.text_primary)
            } else {
                ReleaseCertThemeBridge::draw(bridge.text_secondary)
            };
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    inner_x + 6.0 + inner_w * col_offsets[c_idx],
                    text_y,
                    (inner_w * col_widths[c_idx] - 8.0).max(24.0),
                    16.0,
                ),
                cells[c_idx],
                font_sz,
                color,
            ));
        }
    }
}

pub fn render_telemetry_trend_chart(
    state: &ReleaseCertDashboardState,
    bridge: &ReleaseCertThemeBridge,
    bounds: Rect,
    scale: f32,
    compact: bool,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let panel_rect = snap_rect(bounds, scale);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel_rect,
        radii: [8.0; 4],
        fill: ReleaseCertThemeBridge::draw(bridge.card_bg),
        stroke: ReleaseCertThemeBridge::draw(bridge.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = if compact { 10.0 } else { 14.0 };
    let inner_x = panel_rect.origin.x + pad;
    let inner_w = (panel_rect.size.x - pad * 2.0).max(180.0);

    let title = format!(
        "{} · {}",
        COPY_SECTION_TREND_CHART,
        state.telemetry_series.label()
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            inner_x,
            snap_edge(panel_rect.origin.y + 10.0, scale),
            inner_w * 0.72,
            18.0,
        ),
        &title,
        if compact { 11.5 } else { 12.5 },
        ReleaseCertThemeBridge::draw(bridge.text_primary),
    ));

    let sample_count = state
        .snapshot
        .telemetry_history
        .len()
        .min(RELEASE_CERT_TREND_POINT_CAP);
    let count_text = format!("{COPY_CHART_SAMPLES_LABEL} {sample_count}");
    cmds.push(Draw2dCommand::text(
        Rect::new(
            inner_x + inner_w * 0.72,
            snap_edge(panel_rect.origin.y + 11.0, scale),
            inner_w * 0.28,
            16.0,
        ),
        &count_text,
        if compact { 10.0 } else { 11.0 },
        ReleaseCertThemeBridge::draw(bridge.text_secondary),
    ));

    let footer_h = if compact { 32.0 } else { 38.0 };
    let chart_top = panel_rect.origin.y + 34.0;
    let chart_h = (panel_rect.size.y - 34.0 - footer_h - pad).max(80.0);
    let chart_rect = snap_rect(Rect::new(inner_x, chart_top, inner_w, chart_h), scale);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: chart_rect,
        radii: [6.0; 4],
        fill: ReleaseCertThemeBridge::draw(bridge.chart_bg),
        stroke: ReleaseCertThemeBridge::draw(bridge.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for step in 1..4usize {
        let ratio = step as f32 / 4.0;
        let gy = snap_hairline(chart_rect.origin.y + chart_rect.size.y * ratio, scale);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(chart_rect.origin.x + 1.0, gy),
            end: Vec2::new(chart_rect.origin.x + chart_rect.size.x - 1.0, gy),
            color: ReleaseCertThemeBridge::draw(bridge.chart_grid),
            width: 1.0,
            opacity: 0.65,
        });
    }

    let (min_val, max_val, threshold_val, line_color, threshold_text) = match state.telemetry_series
    {
        TelemetrySeriesMode::AudioCpuLoad => (
            0.0_f32,
            100.0_f32,
            CERT_SLA_AUDIO_CPU_P99_MAX_PERCENT,
            bridge.chart_line_cpu,
            format!("{COPY_CHART_REF_LIMIT} 65.0%"),
        ),
        TelemetrySeriesMode::MemoryFootprint => (
            400.0_f32,
            1200.0_f32,
            CERT_SLA_MEMORY_PEAK_MAX_MIB,
            bridge.chart_line_memory,
            format!("{COPY_CHART_REF_LIMIT} 1024{COPY_UNIT_MIB}"),
        ),
        TelemetrySeriesMode::FrameRateFloor => (
            30.0_f32,
            130.0_f32,
            CERT_SLA_UI_FPS_P01_MIN,
            bridge.chart_line_fps,
            format!("{COPY_CHART_REF_LIMIT} 60{COPY_UNIT_FPS}"),
        ),
    };

    let span = (max_val - min_val).max(1.0);
    let threshold_norm = ((threshold_val - min_val) / span).clamp(0.0, 1.0);
    let threshold_y = snap_hairline(
        chart_rect.origin.y + chart_rect.size.y * (1.0 - threshold_norm),
        scale,
    );
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(chart_rect.origin.x + 2.0, threshold_y),
        end: Vec2::new(chart_rect.origin.x + chart_rect.size.x - 2.0, threshold_y),
        color: ReleaseCertThemeBridge::draw(bridge.chart_threshold_line),
        width: 1.5,
        opacity: 0.9,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            chart_rect.origin.x + 8.0,
            snap_edge((threshold_y - 15.0).max(chart_rect.origin.y + 4.0), scale),
            (chart_rect.size.x - 16.0).max(80.0),
            14.0,
        ),
        &threshold_text,
        10.0,
        ReleaseCertThemeBridge::draw(bridge.text_secondary),
    ));

    let samples = &state.snapshot.telemetry_history;
    if samples.len() >= 2 {
        let count = samples.len().min(RELEASE_CERT_TREND_POINT_CAP);
        let start_idx = samples.len() - count;
        let slice = &samples[start_idx..];
        let step_x = (chart_rect.size.x - 16.0).max(1.0) / (count.saturating_sub(1).max(1) as f32);
        let mut points = Vec::with_capacity(count);
        for (idx, pt) in slice.iter().enumerate() {
            let raw = match state.telemetry_series {
                TelemetrySeriesMode::AudioCpuLoad => pt.audio_cpu_percent,
                TelemetrySeriesMode::MemoryFootprint => pt.memory_mib,
                TelemetrySeriesMode::FrameRateFloor => pt.ui_fps,
            };
            let clamped = if raw.is_finite() {
                raw.clamp(min_val, max_val)
            } else {
                min_val
            };
            let norm = (clamped - min_val) / span;
            let px = snap_edge(chart_rect.origin.x + 8.0 + (idx as f32) * step_x, scale);
            let py = snap_edge(
                chart_rect.origin.y + chart_rect.size.y * (1.0 - norm),
                scale,
            );
            points.push(Vec2::new(px, py));
        }

        cmds.push(Draw2dCommand::Polyline {
            points,
            color: ReleaseCertThemeBridge::draw(line_color),
            width: 2.0,
            closed: false,
            opacity: 1.0,
        });
    }

    let badge_y = chart_rect.origin.y + chart_rect.size.y + 8.0;
    let badge_rect = snap_rect(
        Rect::new(inner_x, badge_y, inner_w, (footer_h - 8.0).max(20.0)),
        scale,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [5.0; 4],
        fill: ReleaseCertThemeBridge::draw(bridge.badge_bg),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    if let Some(selected) = state.selected_scenario_row() {
        let summary_text = format!(
            "{} · {}",
            selected.profile.label(),
            selected.profile.description()
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                badge_rect.origin.x + 8.0,
                snap_edge(badge_rect.origin.y + 6.0, scale),
                (badge_rect.size.x - 16.0).max(60.0),
                16.0,
            ),
            &summary_text,
            if compact { 10.0 } else { 11.0 },
            ReleaseCertThemeBridge::draw(bridge.text_primary),
        ));
    }
}
