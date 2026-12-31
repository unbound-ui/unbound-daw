use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::redundancy_watchdog_ui::copy::{
    COPY_ARMED_OFF, COPY_ARMED_ON, COPY_BTN_ACK_ALERTS, COPY_BTN_ARM_TOGGLE,
    COPY_BTN_MANUAL_FAILOVER, COPY_BTN_POLICY, COPY_BTN_RESET_COUNTERS, COPY_CLOCK_LOCKED,
    COPY_CLOCK_UNLOCKED, COPY_LABEL_CPU, COPY_LABEL_MISSED, COPY_LABEL_NO_EVENTS, COPY_LABEL_RTT,
    COPY_LABEL_SWITCHOVERS, COPY_LABEL_SYNC_LAG, COPY_LABEL_UNDERRUNS, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_SECTION_EVENTS, COPY_SECTION_HEARTBEAT, COPY_SECTION_NODES,
};
use crate::views::redundancy_watchdog_ui::state::{
    FailoverEventSeverity, MAX_VISIBLE_EVENTS, MAX_WATCHDOG_NODES, RedundancyWatchdogState,
    WatchdogNodeHealth, WatchdogNodeRole,
};
use crate::views::redundancy_watchdog_ui::theme_bridge::WatchdogColors;
use crate::views::studio_theme::palette::Rgba8;

fn health_color(health: WatchdogNodeHealth, colors: &WatchdogColors) -> Rgba8 {
    match health {
        WatchdogNodeHealth::Healthy => colors.status_success,
        WatchdogNodeHealth::Degraded => colors.status_warning,
        WatchdogNodeHealth::Unresponsive | WatchdogNodeHealth::Offline => colors.status_error,
    }
}

fn health_soft_color(health: WatchdogNodeHealth, colors: &WatchdogColors) -> Rgba8 {
    match health {
        WatchdogNodeHealth::Healthy => colors.status_success_soft,
        WatchdogNodeHealth::Degraded => colors.status_warning_soft,
        WatchdogNodeHealth::Unresponsive | WatchdogNodeHealth::Offline => colors.status_error_soft,
    }
}

fn severity_color(severity: FailoverEventSeverity, colors: &WatchdogColors) -> Rgba8 {
    match severity {
        FailoverEventSeverity::Info => colors.accent_primary,
        FailoverEventSeverity::Warning => colors.status_warning,
        FailoverEventSeverity::Critical => colors.status_error,
    }
}

fn role_accent(role: WatchdogNodeRole, colors: &WatchdogColors) -> Rgba8 {
    match role {
        WatchdogNodeRole::Primary => colors.accent_primary,
        WatchdogNodeRole::HotStandby => colors.status_success,
        WatchdogNodeRole::ColdSpare => colors.text_secondary,
        WatchdogNodeRole::Monitor => colors.status_warning,
    }
}

pub fn push_header_commands(
    state: &RedundancyWatchdogState,
    rect: Rect,
    colors: &WatchdogColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let worst = state.worst_health();
    let accent = health_color(worst, colors);

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: WatchdogColors::draw2d(colors.panel_bg),
        stroke: WatchdogColors::draw2d(accent),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 8.0,
            (rect.size.x - 320.0).max(160.0),
            18.0,
        ),
        COPY_PANEL_TITLE,
        13.0,
        WatchdogColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 28.0,
            (rect.size.x - 320.0).max(160.0),
            16.0,
        ),
        COPY_PANEL_SUBTITLE,
        10.0,
        WatchdogColors::draw2d(colors.text_secondary),
    ));

    let badge_w = 136.0;
    let badge_h = 24.0;
    let badge_x = rect.origin.x + rect.size.x - badge_w - 14.0;
    let badge_y = rect.origin.y + 8.0;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(badge_x, badge_y, badge_w, badge_h),
        radii: [6.0; 4],
        fill: WatchdogColors::draw2d(health_soft_color(worst, colors)),
        stroke: WatchdogColors::draw2d(accent),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(badge_x + 8.0, badge_y + 4.0, badge_w - 16.0, 16.0),
        state.overall_status_copy(),
        10.5,
        WatchdogColors::draw2d(colors.text_primary),
    ));

    let armed_copy = if state.auto_armed {
        COPY_ARMED_ON
    } else {
        COPY_ARMED_OFF
    };
    let meta = format!(
        "{} · {} · {} {}",
        state.policy.label_zh(),
        armed_copy,
        COPY_LABEL_SWITCHOVERS,
        state.switchover_count
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(badge_x - 160.0, badge_y + 24.0, 296.0, 16.0),
        meta,
        9.5,
        WatchdogColors::draw2d(colors.text_secondary),
    ));

    cmds.len() - start
}

pub fn push_nodes_commands(
    state: &RedundancyWatchdogState,
    rect: Rect,
    colors: &WatchdogColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: WatchdogColors::draw2d(colors.panel_bg),
        stroke: WatchdogColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 6.0,
            rect.size.x - 24.0,
            16.0,
        ),
        COPY_SECTION_NODES,
        11.0,
        WatchdogColors::draw2d(colors.text_primary),
    ));

    let visible_count = state.nodes.len().min(MAX_WATCHDOG_NODES);
    if visible_count == 0 {
        return cmds.len() - start;
    }

    let gap = 8.0;
    let inner_x = rect.origin.x + 12.0;
    let inner_y = rect.origin.y + 26.0;
    let inner_w = (rect.size.x - 24.0).max(200.0);
    let inner_h = (rect.size.y - 36.0).max(50.0);
    let card_w = (inner_w - gap * (visible_count as f32 - 1.0)) / visible_count as f32;

    for (idx, node) in state.nodes.iter().take(visible_count).enumerate() {
        let card_x = inner_x + idx as f32 * (card_w + gap);
        let card_rect = Rect::new(card_x, inner_y, card_w, inner_h);
        let selected = idx == state.selected_node_index;
        let card_fill = if selected {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let card_stroke = if selected {
            colors.selection_border
        } else {
            colors.border_subtle
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [6.0; 4],
            fill: WatchdogColors::draw2d(card_fill),
            stroke: WatchdogColors::draw2d(card_stroke),
            stroke_width: if selected { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        let role_color = role_accent(node.role, colors);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(card_x + 8.0, inner_y + 8.0, 56.0, 16.0),
            radii: [4.0; 4],
            fill: WatchdogColors::draw2d(role_color),
            stroke: WatchdogColors::draw2d(role_color),
            stroke_width: 0.0,
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(card_x + 12.0, inner_y + 9.0, 48.0, 14.0),
            node.role.label_zh(),
            9.0,
            WatchdogColors::draw2d(colors.text_on_accent),
        ));

        let status_color = health_color(node.health, colors);
        cmds.push(Draw2dCommand::text(
            Rect::new(card_x + card_w - 64.0, inner_y + 9.0, 56.0, 14.0),
            node.health.label_zh(),
            9.0,
            WatchdogColors::draw2d(status_color),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(card_x + 8.0, inner_y + 28.0, card_w - 16.0, 16.0),
            node.label.clone(),
            10.5,
            WatchdogColors::draw2d(colors.text_primary),
        ));

        let metrics_line = format!(
            "{} {:.1} ms · {} {:.0}%",
            COPY_LABEL_RTT, node.heartbeat_rtt_ms, COPY_LABEL_CPU, node.cpu_load_pct
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(card_x + 8.0, inner_y + 46.0, card_w - 16.0, 14.0),
            metrics_line,
            9.5,
            WatchdogColors::draw2d(colors.text_secondary),
        ));

        let bar_bg = Rect::new(card_x + 8.0, inner_y + 64.0, (card_w - 16.0).max(20.0), 6.0);
        let cpu_ratio = (node.cpu_load_pct / 100.0).clamp(0.0, 1.0);
        let bar_fill = Rect::new(
            bar_bg.origin.x,
            bar_bg.origin.y,
            bar_bg.size.x * cpu_ratio,
            bar_bg.size.y,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bar_bg,
            radii: [3.0; 4],
            fill: WatchdogColors::draw2d(colors.overlay_bg),
            stroke: WatchdogColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        let bar_color = if node.cpu_load_pct >= 85.0 {
            colors.status_error
        } else if node.cpu_load_pct >= 65.0 {
            colors.status_warning
        } else {
            colors.status_success
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bar_fill,
            radii: [3.0; 4],
            fill: WatchdogColors::draw2d(bar_color),
            stroke: WatchdogColors::draw2d(bar_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let clock_copy = if node.clock_locked {
            COPY_CLOCK_LOCKED
        } else {
            COPY_CLOCK_UNLOCKED
        };
        let footer_line = format!(
            "{} {:.1} ms · {} {} · {} {} · {}",
            COPY_LABEL_SYNC_LAG,
            node.sync_lag_ms,
            COPY_LABEL_UNDERRUNS,
            node.buffer_underruns,
            COPY_LABEL_MISSED,
            node.missed_heartbeats,
            clock_copy
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(card_x + 8.0, inner_y + 74.0, card_w - 16.0, 14.0),
            footer_line,
            8.5,
            WatchdogColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.len() - start
}

pub fn push_heartbeat_commands(
    state: &RedundancyWatchdogState,
    rect: Rect,
    colors: &WatchdogColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: WatchdogColors::draw2d(colors.panel_bg),
        stroke: WatchdogColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 6.0,
            rect.size.x - 24.0,
            16.0,
        ),
        COPY_SECTION_HEARTBEAT,
        11.0,
        WatchdogColors::draw2d(colors.text_primary),
    ));

    let chart_rect = Rect::new(
        rect.origin.x + 12.0,
        rect.origin.y + 26.0,
        (rect.size.x - 24.0).max(160.0),
        (rect.size.y - 36.0).max(28.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: chart_rect,
        radii: [5.0; 4],
        fill: WatchdogColors::draw2d(colors.card_bg),
        stroke: WatchdogColors::draw2d(colors.divider),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let count = state.heartbeat_history.len();
    if count == 0 {
        return cmds.len() - start;
    }

    let max_rtt = state
        .heartbeat_history
        .iter()
        .map(|s| s.rtt_ms)
        .fold(5.0_f32, f32::max);
    let slot_w = (chart_rect.size.x - 16.0) / count as f32;
    let bar_w = (slot_w * 0.65).clamp(4.0, 22.0);
    let inner_bottom = chart_rect.origin.y + chart_rect.size.y - 6.0;
    let max_bar_h = (chart_rect.size.y - 12.0).max(8.0);

    for (idx, sample) in state.heartbeat_history.iter().enumerate() {
        let ratio = (sample.rtt_ms / max_rtt).clamp(0.08, 1.0);
        let h = max_bar_h * ratio;
        let x = chart_rect.origin.x + 8.0 + idx as f32 * slot_w + (slot_w - bar_w) * 0.5;
        let y = inner_bottom - h;
        let bar_color = if sample.dropped {
            colors.status_error
        } else if sample.rtt_ms > 3.5 {
            colors.status_warning
        } else {
            colors.status_success
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, y, bar_w, h),
            radii: [2.0; 4],
            fill: WatchdogColors::draw2d(bar_color),
            stroke: WatchdogColors::draw2d(bar_color),
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }

    cmds.len() - start
}

pub fn push_events_commands(
    state: &RedundancyWatchdogState,
    rect: Rect,
    colors: &WatchdogColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: WatchdogColors::draw2d(colors.panel_bg),
        stroke: WatchdogColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 6.0,
            rect.size.x - 24.0,
            16.0,
        ),
        COPY_SECTION_EVENTS,
        11.0,
        WatchdogColors::draw2d(colors.text_primary),
    ));

    if state.failover_events.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 12.0,
                rect.origin.y + 28.0,
                rect.size.x - 24.0,
                16.0,
            ),
            COPY_LABEL_NO_EVENTS,
            10.0,
            WatchdogColors::draw2d(colors.text_secondary),
        ));
        return cmds.len() - start;
    }

    let row_h = 18.0;
    let base_y = rect.origin.y + 24.0;
    let max_rows = ((rect.size.y - 28.0) / row_h).floor().max(1.0) as usize;
    let visible = max_rows.min(MAX_VISIBLE_EVENTS);

    for (idx, event) in state.failover_events.iter().take(visible).enumerate() {
        let y = base_y + idx as f32 * row_h;
        let sev_color = severity_color(event.severity, colors);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x + 12.0, y + 2.0, 38.0, 14.0),
            radii: [3.0; 4],
            fill: WatchdogColors::draw2d(sev_color),
            stroke: WatchdogColors::draw2d(sev_color),
            stroke_width: 0.0,
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 16.0, y + 2.0, 30.0, 14.0),
            event.severity.label_zh(),
            8.5,
            WatchdogColors::draw2d(colors.text_on_accent),
        ));
        let line = format!(
            "[{}] {} → {} · {} ({:.1} ms)",
            event.timestamp_label,
            event.source_label,
            event.target_label,
            event.summary,
            event.switchover_ms
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 56.0,
                y + 2.0,
                (rect.size.x - 68.0).max(120.0),
                14.0,
            ),
            line,
            9.5,
            WatchdogColors::draw2d(colors.text_primary),
        ));
    }

    cmds.len() - start
}

pub fn push_footer_commands(
    state: &RedundancyWatchdogState,
    rect: Rect,
    colors: &WatchdogColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: WatchdogColors::draw2d(colors.panel_bg),
        stroke: WatchdogColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let buttons = [
        COPY_BTN_POLICY,
        COPY_BTN_ARM_TOGGLE,
        COPY_BTN_MANUAL_FAILOVER,
        COPY_BTN_ACK_ALERTS,
        COPY_BTN_RESET_COUNTERS,
    ];
    let gap = 8.0;
    let btn_w = ((rect.size.x - 24.0 - gap * (buttons.len() as f32 - 1.0)) / buttons.len() as f32)
        .max(60.0);
    let btn_h = (rect.size.y - 12.0).max(24.0);
    let y = rect.origin.y + (rect.size.y - btn_h) * 0.5;

    for (idx, label) in buttons.iter().enumerate() {
        let x = rect.origin.x + 12.0 + idx as f32 * (btn_w + gap);
        let focused = state.focus_index == idx;
        let is_primary_action = idx == 2;
        let fill = if is_primary_action {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let stroke = if focused {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let text_color = if is_primary_action {
            colors.text_on_accent
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, y, btn_w, btn_h),
            radii: [5.0; 4],
            fill: WatchdogColors::draw2d(fill),
            stroke: WatchdogColors::draw2d(stroke),
            stroke_width: if focused { 1.5 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 8.0, y + (btn_h - 14.0) * 0.5, btn_w - 16.0, 14.0),
            *label,
            10.0,
            WatchdogColors::draw2d(text_color),
        ));
    }

    cmds.len() - start
}
