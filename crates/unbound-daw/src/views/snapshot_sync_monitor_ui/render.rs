use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::snapshot_sync_monitor_ui::copy::{
    COPY_BADGE_CONFLICT, COPY_BADGE_MODIFIED, COPY_BADGE_NO_CONFLICT, COPY_BADGE_SKIPPED,
    COPY_BTN_APPLY_PATCH, COPY_BTN_EXPORT_PATCH, COPY_BTN_MANUAL_RESYNC, COPY_BTN_SWAP,
    COPY_COL_CHANGED, COPY_COL_CONFLICT, COPY_COL_DOMAIN, COPY_COL_PRUNED, COPY_COL_ROOT_HEX,
    COPY_EMPTY_DOMAINS, COPY_EMPTY_HISTORY, COPY_GATE_BLOCKED, COPY_GATE_READY, COPY_LABEL_BASE,
    COPY_LABEL_CHANGED_TOTAL, COPY_LABEL_CONFLICT_TOTAL, COPY_LABEL_ROOT_HASH, COPY_LABEL_TARGET,
    COPY_METRIC_DRIFT_PPM, COPY_METRIC_HARD_RESYNCS, COPY_METRIC_LOCK_STATE, COPY_METRIC_OFFSET_MS,
    COPY_METRIC_RTT_MS, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_PATCH_RULE_HINT,
    COPY_PATCH_SUMMARY_LABEL, COPY_SECTION_DOMAIN_TABLE, COPY_SECTION_OFFSET_CHART,
    COPY_SECTION_PATCH_GATE, COPY_SECTION_SYNC_TELEMETRY, COPY_TAB_MERKLE_DIFF,
    COPY_TAB_PATCH_PREVIEW, COPY_TAB_SYNC_MONITOR, format_count, format_signed_ms,
    format_signed_ppm, format_unsigned_ms,
};
use crate::views::snapshot_sync_monitor_ui::layout::SnapshotSyncLayout;
use crate::views::snapshot_sync_monitor_ui::state::{
    Draw2dFrameOutput, MAX_OFFSET_HISTORY_POINTS, MAX_VISIBLE_DOMAIN_ROWS,
    SNAPSHOT_SYNC_STUDIO_MAX_PRIMITIVES, SnapshotSyncColors, SnapshotSyncTab,
    SnapshotSyncUiSnapshot, sanitize_finite,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn tab_label(tab: SnapshotSyncTab) -> &'static str {
    match tab {
        SnapshotSyncTab::MerkleDiffTree => COPY_TAB_MERKLE_DIFF,
        SnapshotSyncTab::PatchPreview => COPY_TAB_PATCH_PREVIEW,
        SnapshotSyncTab::PlaybackSyncMonitor => COPY_TAB_SYNC_MONITOR,
    }
}

pub fn render_snapshot_sync_frame(
    state: &SnapshotSyncUiSnapshot,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Draw2dFrameOutput {
    let layout = SnapshotSyncLayout::compute(viewport_size);
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let colors = SnapshotSyncColors::from_tokens(tokens);
    let mut cmds = Vec::with_capacity(256);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [0.0; 4],
        fill: SnapshotSyncColors::draw2d(colors.canvas_bg),
        stroke: SnapshotSyncColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(state, &layout, &colors, &mut cmds);
    push_tabs(state, &layout, &colors, &mut cmds);

    match state.active_tab {
        SnapshotSyncTab::MerkleDiffTree => {
            push_merkle_diff_table(state, &layout, &colors, &mut cmds);
        }
        SnapshotSyncTab::PatchPreview => {
            push_patch_preview(state, &layout, &colors, &mut cmds);
        }
        SnapshotSyncTab::PlaybackSyncMonitor => {
            push_sync_monitor(state, &layout, &colors, &mut cmds);
        }
    }

    push_footer(state, &layout, &colors, &mut cmds);

    let primitive_count = cmds.len();
    debug_assert!(primitive_count <= SNAPSHOT_SYNC_STUDIO_MAX_PRIMITIVES);

    Draw2dFrameOutput {
        theme_id,
        commands: cmds,
        primitive_count,
    }
}

fn push_header(
    state: &SnapshotSyncUiSnapshot,
    layout: &SnapshotSyncLayout,
    colors: &SnapshotSyncColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let rect = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: SnapshotSyncColors::draw2d(colors.panel_bg),
        stroke: SnapshotSyncColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, 360.0, 22.0),
        COPY_PANEL_TITLE,
        15.0,
        SnapshotSyncColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 38.0, 420.0, 16.0),
        COPY_PANEL_SUBTITLE,
        10.5,
        SnapshotSyncColors::draw2d(colors.text_secondary),
    ));

    let badge_specs = [
        (
            format!("{} {}", COPY_LABEL_ROOT_HASH, state.merkle_root_short_hex),
            colors.lcd_border,
        ),
        (
            format!(
                "{} {}",
                COPY_LABEL_CHANGED_TOTAL, state.total_changed_entities
            ),
            colors.accent_primary,
        ),
        (
            format!("{} {}", COPY_LABEL_CONFLICT_TOTAL, state.total_conflicts),
            if state.total_conflicts > 0 {
                colors.status_error
            } else {
                colors.status_success
            },
        ),
    ];

    let badge_w = 148.0;
    let badge_h = 28.0;
    let badge_gap = 8.0;
    let start_x = rect.origin.x + rect.size.x - 14.0 - (badge_w * 3.0 + badge_gap * 2.0);
    let badge_y = rect.origin.y + 20.0;

    for (idx, (label, border_color)) in badge_specs.into_iter().enumerate() {
        let bx = start_x + idx as f32 * (badge_w + badge_gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, badge_y, badge_w, badge_h),
            radii: [5.0; 4],
            fill: SnapshotSyncColors::draw2d(colors.card_bg),
            stroke: SnapshotSyncColors::draw2d(border_color),
            stroke_width: 1.1,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(bx + 10.0, badge_y + 6.0, badge_w - 20.0, 16.0),
            &label,
            10.5,
            SnapshotSyncColors::draw2d(colors.text_primary),
        ));
    }
}

fn push_tabs(
    state: &SnapshotSyncUiSnapshot,
    layout: &SnapshotSyncLayout,
    colors: &SnapshotSyncColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    for (idx, tab) in SnapshotSyncTab::ALL.iter().enumerate() {
        let rect = layout.tab_rects[idx];
        let active = state.active_tab == *tab;
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: SnapshotSyncColors::draw2d(if active {
                colors.selection_fill
            } else {
                colors.panel_bg
            }),
            stroke: SnapshotSyncColors::draw2d(if active {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if active { 1.4 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 12.0,
                rect.origin.y + 9.0,
                rect.size.x - 24.0,
                16.0,
            ),
            tab_label(*tab),
            11.0,
            SnapshotSyncColors::draw2d(if active {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.swap_btn_rect,
        radii: [6.0; 4],
        fill: SnapshotSyncColors::draw2d(colors.card_bg),
        stroke: SnapshotSyncColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.swap_btn_rect.origin.x + 12.0,
            layout.swap_btn_rect.origin.y + 9.0,
            layout.swap_btn_rect.size.x - 24.0,
            16.0,
        ),
        COPY_BTN_SWAP,
        11.0,
        SnapshotSyncColors::draw2d(colors.text_primary),
    ));
}

fn push_merkle_diff_table(
    state: &SnapshotSyncUiSnapshot,
    layout: &SnapshotSyncLayout,
    colors: &SnapshotSyncColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let rect = layout.body_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: SnapshotSyncColors::draw2d(colors.panel_bg),
        stroke: SnapshotSyncColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 12.0, 260.0, 18.0),
        COPY_SECTION_DOMAIN_TABLE,
        12.5,
        SnapshotSyncColors::draw2d(colors.text_primary),
    ));

    let pair_info = format!(
        "{}：{}  →  {}：{}",
        COPY_LABEL_BASE, state.base_snapshot_label, COPY_LABEL_TARGET, state.target_snapshot_label
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 280.0,
            rect.origin.y + 13.0,
            (rect.size.x - 296.0).max(200.0),
            16.0,
        ),
        &pair_info,
        10.5,
        SnapshotSyncColors::draw2d(colors.text_secondary),
    ));

    let inner_x = rect.origin.x + 16.0;
    let inner_w = (rect.size.x - 32.0).max(480.0);
    let col_domain_w = inner_w * 0.28;
    let col_changed_w = inner_w * 0.12;
    let col_pruned_w = inner_w * 0.22;
    let col_conflict_w = inner_w * 0.14;
    let col_hex_w =
        (inner_w - col_domain_w - col_changed_w - col_pruned_w - col_conflict_w).max(80.0);

    let x_domain = inner_x;
    let x_changed = x_domain + col_domain_w;
    let x_pruned = x_changed + col_changed_w;
    let x_conflict = x_pruned + col_pruned_w;
    let x_hex = x_conflict + col_conflict_w;

    let head_y = rect.origin.y + 42.0;
    for (x, w, label) in [
        (x_domain, col_domain_w, COPY_COL_DOMAIN),
        (x_changed, col_changed_w, COPY_COL_CHANGED),
        (x_pruned, col_pruned_w, COPY_COL_PRUNED),
        (x_conflict, col_conflict_w, COPY_COL_CONFLICT),
        (x_hex, col_hex_w, COPY_COL_ROOT_HEX),
    ] {
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 8.0, head_y, w - 12.0, 16.0),
            label,
            10.0,
            SnapshotSyncColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(inner_x, head_y + 22.0),
        end: Vec2::new(inner_x + inner_w, head_y + 22.0),
        color: SnapshotSyncColors::draw2d(colors.divider),
        width: 1.0,
        opacity: 1.0,
    });

    if state.domain_rows.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x + 12.0, head_y + 44.0, inner_w - 24.0, 20.0),
            COPY_EMPTY_DOMAINS,
            11.5,
            SnapshotSyncColors::draw2d(colors.text_disabled),
        ));
        return;
    }

    let row_h = 36.0;
    let row_gap = 6.0;
    let list_y = head_y + 32.0;

    for (idx, row) in state
        .domain_rows
        .iter()
        .take(MAX_VISIBLE_DOMAIN_ROWS)
        .enumerate()
    {
        let ry = list_y + idx as f32 * (row_h + row_gap);
        let row_rect = Rect::new(inner_x, ry, inner_w, row_h);
        let stroke_color = if row.conflict_count > 0 {
            colors.status_error
        } else if row.skipped_unchanged {
            colors.border_subtle
        } else {
            colors.accent_soft
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [5.0; 4],
            fill: SnapshotSyncColors::draw2d(colors.card_bg),
            stroke: SnapshotSyncColors::draw2d(stroke_color),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(x_domain + 8.0, ry + 10.0, col_domain_w - 16.0, 16.0),
            &row.domain_label_zh,
            11.0,
            SnapshotSyncColors::draw2d(colors.text_primary),
        ));

        let changed_text = row.changed_count.to_string();
        cmds.push(Draw2dCommand::text(
            Rect::new(x_changed + 8.0, ry + 10.0, col_changed_w - 16.0, 16.0),
            &changed_text,
            11.0,
            SnapshotSyncColors::draw2d(if row.changed_count > 0 {
                colors.accent_primary
            } else {
                colors.text_secondary
            }),
        ));

        let pruned_label = if row.skipped_unchanged {
            COPY_BADGE_SKIPPED
        } else {
            COPY_BADGE_MODIFIED
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(x_pruned + 8.0, ry + 10.0, col_pruned_w - 16.0, 16.0),
            pruned_label,
            10.5,
            SnapshotSyncColors::draw2d(if row.skipped_unchanged {
                colors.text_secondary
            } else {
                colors.status_warning
            }),
        ));

        let conflict_label = if row.conflict_count > 0 {
            format!("{} ({})", COPY_BADGE_CONFLICT, row.conflict_count)
        } else {
            COPY_BADGE_NO_CONFLICT.to_string()
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(x_conflict + 8.0, ry + 10.0, col_conflict_w - 16.0, 16.0),
            &conflict_label,
            10.5,
            SnapshotSyncColors::draw2d(if row.conflict_count > 0 {
                colors.status_error
            } else {
                colors.status_success
            }),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(x_hex + 8.0, ry + 10.0, col_hex_w - 16.0, 16.0),
            &row.root_short_hex,
            10.5,
            SnapshotSyncColors::draw2d(colors.lcd_digits),
        ));
    }
}

fn push_patch_preview(
    state: &SnapshotSyncUiSnapshot,
    layout: &SnapshotSyncLayout,
    colors: &SnapshotSyncColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let rect = layout.body_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: SnapshotSyncColors::draw2d(colors.panel_bg),
        stroke: SnapshotSyncColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 14.0, 260.0, 18.0),
        COPY_SECTION_PATCH_GATE,
        12.5,
        SnapshotSyncColors::draw2d(colors.text_primary),
    ));

    let gate_color = if state.can_apply_patch {
        colors.status_success
    } else {
        colors.status_error
    };
    let gate_text = if state.can_apply_patch {
        COPY_GATE_READY
    } else {
        COPY_GATE_BLOCKED
    };

    let gate_rect = Rect::new(
        rect.origin.x + 16.0,
        rect.origin.y + 46.0,
        (rect.size.x - 32.0).max(320.0),
        46.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: gate_rect,
        radii: [6.0; 4],
        fill: SnapshotSyncColors::draw2d(colors.card_bg),
        stroke: SnapshotSyncColors::draw2d(gate_color),
        stroke_width: 1.4,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(gate_rect.origin.x + 20.0, gate_rect.origin.y + 23.0),
        radius: 6.0,
        fill: SnapshotSyncColors::draw2d(gate_color),
        stroke: SnapshotSyncColors::draw2d(gate_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            gate_rect.origin.x + 36.0,
            gate_rect.origin.y + 14.0,
            gate_rect.size.x - 48.0,
            18.0,
        ),
        gate_text,
        12.0,
        SnapshotSyncColors::draw2d(colors.text_primary),
    ));

    let summary_y = gate_rect.origin.y + 66.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, summary_y, 200.0, 18.0),
        COPY_PATCH_SUMMARY_LABEL,
        11.5,
        SnapshotSyncColors::draw2d(colors.text_secondary),
    ));

    let stats_line = format!(
        "{}：{}  ·  {}：{}  ·  已剪枝域：{} / {}",
        COPY_LABEL_CHANGED_TOTAL,
        state.total_changed_entities,
        COPY_LABEL_CONFLICT_TOTAL,
        state.total_conflicts,
        state.skipped_domain_count(),
        state.domain_rows.len()
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 16.0,
            summary_y + 28.0,
            (rect.size.x - 32.0).max(320.0),
            18.0,
        ),
        &stats_line,
        11.5,
        SnapshotSyncColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 16.0,
            summary_y + 58.0,
            (rect.size.x - 32.0).max(320.0),
            18.0,
        ),
        COPY_PATCH_RULE_HINT,
        10.5,
        SnapshotSyncColors::draw2d(colors.text_secondary),
    ));
}

fn push_sync_monitor(
    state: &SnapshotSyncUiSnapshot,
    layout: &SnapshotSyncLayout,
    colors: &SnapshotSyncColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let rect = layout.body_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: SnapshotSyncColors::draw2d(colors.panel_bg),
        stroke: SnapshotSyncColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 16.0, rect.origin.y + 12.0, 260.0, 18.0),
        COPY_SECTION_SYNC_TELEMETRY,
        12.5,
        SnapshotSyncColors::draw2d(colors.text_primary),
    ));

    let monitor = &state.sync_monitor;
    let cards = [
        (COPY_METRIC_LOCK_STATE, monitor.lock_state_label_zh.clone()),
        (COPY_METRIC_OFFSET_MS, format_signed_ms(monitor.offset_ms)),
        (COPY_METRIC_RTT_MS, format_unsigned_ms(monitor.rtt_ms)),
        (COPY_METRIC_DRIFT_PPM, format_signed_ppm(monitor.drift_ppm)),
        (
            COPY_METRIC_HARD_RESYNCS,
            format_count(monitor.hard_resync_count),
        ),
    ];

    let inner_x = rect.origin.x + 16.0;
    let inner_w = (rect.size.x - 32.0).max(480.0);
    let card_gap = 10.0;
    let card_w = (inner_w - card_gap * 4.0) / 5.0;
    let card_y = rect.origin.y + 38.0;
    let card_h = 56.0;

    for (idx, (title, value)) in cards.into_iter().enumerate() {
        let cx = inner_x + idx as f32 * (card_w + card_gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx, card_y, card_w, card_h),
            radii: [6.0; 4],
            fill: SnapshotSyncColors::draw2d(colors.lcd_bg),
            stroke: SnapshotSyncColors::draw2d(colors.lcd_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 10.0, card_y + 8.0, card_w - 20.0, 14.0),
            title,
            9.5,
            SnapshotSyncColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 10.0, card_y + 28.0, card_w - 20.0, 18.0),
            &value,
            12.0,
            SnapshotSyncColors::draw2d(colors.lcd_digits),
        ));
    }

    let chart = layout.chart_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: chart,
        radii: [6.0; 4],
        fill: SnapshotSyncColors::draw2d(colors.card_bg),
        stroke: SnapshotSyncColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(chart.origin.x + 12.0, chart.origin.y + 8.0, 260.0, 16.0),
        COPY_SECTION_OFFSET_CHART,
        10.5,
        SnapshotSyncColors::draw2d(colors.text_secondary),
    ));

    let plot_x = chart.origin.x + 16.0;
    let plot_y = chart.origin.y + 32.0;
    let plot_w = (chart.size.x - 32.0).max(160.0);
    let plot_h = (chart.size.y - 46.0).max(60.0);
    let zero_y = plot_y + plot_h * 0.5;

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot_x, zero_y),
        end: Vec2::new(plot_x + plot_w, zero_y),
        color: SnapshotSyncColors::draw2d(colors.divider),
        width: 1.0,
        opacity: 1.0,
    });

    if monitor.offset_history_ms.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(plot_x + 8.0, zero_y - 10.0, plot_w - 16.0, 18.0),
            COPY_EMPTY_HISTORY,
            11.0,
            SnapshotSyncColors::draw2d(colors.text_disabled),
        ));
        return;
    }

    let points: Vec<f32> = monitor
        .offset_history_ms
        .iter()
        .take(MAX_OFFSET_HISTORY_POINTS)
        .copied()
        .map(sanitize_finite)
        .collect();

    let mut max_abs = 2.0_f32;
    for value in &points {
        let abs = value.abs();
        if abs > max_abs {
            max_abs = abs;
        }
    }

    let denom = (points.len().saturating_sub(1)).max(1) as f32;
    let mut prev: Option<Vec2> = None;
    for (idx, value) in points.iter().enumerate() {
        let px = plot_x + (idx as f32 / denom) * plot_w;
        let norm = (value / max_abs).clamp(-1.0, 1.0);
        let py = zero_y - norm * (plot_h * 0.44);
        let current = Vec2::new(px, py);

        if let Some(last) = prev {
            cmds.push(Draw2dCommand::Line {
                start: last,
                end: current,
                color: SnapshotSyncColors::draw2d(colors.accent_primary),
                width: 1.8,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::Circle {
            center: current,
            radius: 2.6,
            fill: SnapshotSyncColors::draw2d(colors.accent_primary),
            stroke: SnapshotSyncColors::draw2d(colors.card_bg),
            stroke_width: 0.6,
            opacity: 1.0,
        });
        prev = Some(current);
    }
}

fn push_footer(
    state: &SnapshotSyncUiSnapshot,
    layout: &SnapshotSyncLayout,
    colors: &SnapshotSyncColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let footer = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: footer,
        radii: [8.0; 4],
        fill: SnapshotSyncColors::draw2d(colors.panel_bg),
        stroke: SnapshotSyncColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let hint = if state.can_apply_patch {
        COPY_GATE_READY
    } else {
        COPY_GATE_BLOCKED
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            footer.origin.x + 14.0,
            footer.origin.y + 18.0,
            (layout.resync_btn_rect.origin.x - footer.origin.x - 24.0).max(120.0),
            18.0,
        ),
        hint,
        10.5,
        SnapshotSyncColors::draw2d(if state.can_apply_patch {
            colors.status_success
        } else {
            colors.status_error
        }),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.resync_btn_rect,
        radii: [6.0; 4],
        fill: SnapshotSyncColors::draw2d(colors.card_bg),
        stroke: SnapshotSyncColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.resync_btn_rect.origin.x + 12.0,
            layout.resync_btn_rect.origin.y + 9.0,
            layout.resync_btn_rect.size.x - 24.0,
            16.0,
        ),
        COPY_BTN_MANUAL_RESYNC,
        10.5,
        SnapshotSyncColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.export_btn_rect,
        radii: [6.0; 4],
        fill: SnapshotSyncColors::draw2d(colors.card_bg),
        stroke: SnapshotSyncColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.export_btn_rect.origin.x + 14.0,
            layout.export_btn_rect.origin.y + 9.0,
            layout.export_btn_rect.size.x - 28.0,
            16.0,
        ),
        COPY_BTN_EXPORT_PATCH,
        10.5,
        SnapshotSyncColors::draw2d(colors.text_primary),
    ));

    let apply_enabled = state.can_apply_patch;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.apply_btn_rect,
        radii: [6.0; 4],
        fill: SnapshotSyncColors::draw2d(if apply_enabled {
            colors.accent_primary
        } else {
            colors.overlay_bg
        }),
        stroke: SnapshotSyncColors::draw2d(if apply_enabled {
            colors.accent_primary
        } else {
            colors.border_subtle
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.apply_btn_rect.origin.x + 14.0,
            layout.apply_btn_rect.origin.y + 9.0,
            layout.apply_btn_rect.size.x - 28.0,
            16.0,
        ),
        COPY_BTN_APPLY_PATCH,
        10.5,
        SnapshotSyncColors::draw2d(if apply_enabled {
            colors.text_on_accent
        } else {
            colors.text_disabled
        }),
    ));
}
